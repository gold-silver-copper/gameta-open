//! `people.ron`: the game's rules for people, designed and tuned by
//! playing (`docs/rewrite-contract.md`, rewrite 2): the rig's sizes, its
//! hit zones, what each cartridge does to them, armour by class, bleeding,
//! going down, the flinch of a hit, the aim's sway and the recoil spring,
//! and the ragdoll a body becomes.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::content::items::Load;

/// A capsule: its radius and the length of its middle (m; the whole is
/// `length_m + 2 radius_m` long).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Capsule {
    pub radius_m: f32,
    pub length_m: f32,
}

/// The rig's sizes standing (m): the joints' heights and spreads, and each
/// part's capsule (its hit zone and its ragdoll's matter).
#[derive(Debug, Clone, Deserialize)]
pub struct RigDef {
    /// The hip joints' height, and their spread from the middle.
    pub hip_m: f32,
    pub hip_lateral_m: f32,
    /// The waist (the pelvis's top, the torso's foot) over the hips.
    pub waist_m: f32,
    /// The shoulder joints' height, and their spread from the middle.
    pub shoulder_m: f32,
    pub shoulder_lateral_m: f32,
    /// The head's middle over the shoulders, and the eyes over it.
    pub head_m: f32,
    pub eyes_m: f32,
    /// How far the hips drop crouched, and prone.
    pub crouch_m: f32,
    pub prone_m: f32,
    /// How high a foot lifts as it swings forward (how far it reaches
    /// is the walk's: `body::rig::foot`).
    pub lift_m: f32,
    pub head: Capsule,
    pub torso: Capsule,
    pub pelvis: Capsule,
    pub upper_arm: Capsule,
    pub forearm: Capsule,
    pub hand: Capsule,
    pub thigh: Capsule,
    pub shin: Capsule,
    pub foot: Capsule,
}

/// A part's kind for the rules, its side left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum Zone {
    Head,
    Torso,
    Pelvis,
    Arm,
    Hand,
    Leg,
    Foot,
}

/// What a hit on a zone does: its damage times the round's, and the
/// bleeding it opens per hp of damage (hp/s per hp).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct ZoneRule {
    pub damage: f32,
    pub bleed: f32,
}

/// How hard a round is to stop, easiest first: what stops one stops those
/// before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, Deserialize)]
pub enum Threat {
    Pistol,
    Magnum,
    Rifle,
    Heavy,
    Piercing,
}

impl Threat {
    /// This threat `by` steps harder (or easier), staying in range.
    pub fn stepped(self, by: i8) -> Self {
        let all = [
            Self::Pistol,
            Self::Magnum,
            Self::Rifle,
            Self::Heavy,
            Self::Piercing,
        ];
        let at = all.iter().position(|t| *t == self).unwrap_or(0) as i8 + by;
        all.get(at.clamp(0, all.len() as i8 - 1) as usize)
            .copied()
            .unwrap_or(self)
    }
}

/// What a kind of round does beyond its cartridge's: its damage times
/// `damage`, its threat `threat` steps harder, its through-body share
/// times `through`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct LoadRule {
    pub damage: f32,
    pub threat: i8,
    pub through: f32,
}

/// A cartridge's round: its damage (hp, each pellet's for a shot shell) at
/// the muzzle, and how hard it is to stop. A round slowed by what it went
/// through does `damage · sqrt(its energy / its muzzle energy)`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct RoundRule {
    pub damage: f32,
    pub threat: Threat,
    /// The share of its energy a round keeps through a body it does not
    /// stop in (rifle rounds go through; pistol rounds stay in).
    pub through_body: f32,
}

/// Armour of a kind: the threat it stops, how many hits it stops before it
/// is worn through, the share of the damage that still comes through as a
/// blow when it stops a round, and the share of damage a round it does not
/// stop keeps.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct ArmourRule {
    pub stops: Threat,
    pub hits: u32,
    pub blunt: f32,
    pub through: f32,
}

/// Health: what a body starts with, where it goes down (on the floor,
/// out of the fight, still bleeding), how fast it bleeds down at least,
/// and the most one wound bleeds (hp/s).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct HealthRule {
    pub hp: f32,
    pub down_hp: f32,
    pub down_bleed_hp_s: f32,
    pub wound_most_hp_s: f32,
    /// The share of a hit's damage the player takes (a designed mercy).
    pub player_takes: f32,
}

/// A hit's flinch: how long, how far it throws the aim (rad), and the
/// share of its pace the body keeps meanwhile.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct FlinchRule {
    pub s: f32,
    pub aim_rad: f32,
    pub pace: f32,
    /// How far the body shows it, the upper body thrown along the hit (m).
    pub show_m: f32,
}

/// The aim's wander (rad, the amplitude), standing still, and times what
/// for crouching, moving (per m/s) and a handgun; how fast it wanders
/// (rad/s of its slowest wave).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct SwayRule {
    pub rad: f32,
    pub crouched: f32,
    pub per_mps: f32,
    pub handgun: f32,
    pub rate: f32,
}

/// The recoil: a shot's kick is the momentum that left the muzzle over
/// the gun's mass (the gun's recoil speed, m/s), turned into the aim's
/// climb (rad/s per m/s) and a push back along the bore (m/s per m/s),
/// times `handgun` for a gun held out in the hands; a share of the climb
/// goes to a side (either way, by chance). The aim's spring pulls it back
/// at `stiffness` (1/s², its natural rate squared) damped by `damping`
/// (1: critical).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct RecoilRule {
    pub climb_per_mps: f32,
    pub back_per_mps: f32,
    pub side_share: f32,
    pub handgun: f32,
    pub stiffness: f32,
    pub damping: f32,
}

/// The ragdoll a body becomes as it falls: its mass (kg, shared over its
/// parts by their volume), how far its joints swing (rad), how its limbs
/// are damped (1/s), the push the killing round gives it (times the
/// round's momentum), and how many lie live at once (the oldest frozen
/// past it).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct RagdollRule {
    pub body_kg: f32,
    pub swing_rad: f32,
    pub twist_rad: f32,
    pub damping_per_s: f32,
    pub push: f32,
    pub live: usize,
}

/// `people.ron`.
#[derive(Debug, Clone, Deserialize)]
pub struct PeopleRules {
    /// The material a body's ragdoll and its wounds' struck matter are.
    pub flesh: String,
    pub rig: RigDef,
    pub zones: BTreeMap<Zone, ZoneRule>,
    /// By cartridge (the ammunition's `cartridge`).
    pub rounds: BTreeMap<String, RoundRule>,
    /// By the kind of round (the ammunition's `load`).
    pub loads: BTreeMap<Load, LoadRule>,
    /// By armour class (the armour's `class`).
    pub armour: BTreeMap<String, ArmourRule>,
    pub moves: MoveRule,
    pub health: HealthRule,
    pub flinch: FlinchRule,
    pub sway: SwayRule,
    pub recoil: RecoilRule,
    pub ragdoll: RagdollRule,
    pub kick: crate::body::kick::KickRule,
    /// A fragment's damage for each joule of its energy (hp/J).
    pub fragment_hp_per_j: f32,
}

impl PeopleRules {
    /// What is wrong with it: a zone left out, a size or a rate not above
    /// nought, a share past 0 to 1.
    pub fn problem(&self) -> Option<String> {
        let zones = [
            Zone::Head,
            Zone::Torso,
            Zone::Pelvis,
            Zone::Arm,
            Zone::Hand,
            Zone::Leg,
            Zone::Foot,
        ];
        if let Some(z) = zones.iter().find(|z| !self.zones.contains_key(z)) {
            return Some(format!("zones: {z:?} missing"));
        }
        let r = &self.rig;
        let capsules = [
            r.head,
            r.torso,
            r.pelvis,
            r.upper_arm,
            r.forearm,
            r.hand,
            r.thigh,
            r.shin,
            r.foot,
        ];
        let sizes =
            capsules
                .iter()
                .map(|c| c.radius_m)
                .chain([r.hip_m, r.shoulder_m, r.head_m, r.waist_m]);
        if sizes
            .into_iter()
            .any(|v| !(v.is_finite() && v > 0.0 && v <= 10.0))
        {
            return Some("rig: every size above 0 and at most 10 m".into());
        }
        if !(self.health.hp.is_finite() && self.health.hp > 0.0) {
            return Some("health.hp: above 0".into());
        }
        if capsules.iter().any(|c| !(0.0..=10.0).contains(&c.length_m)) {
            return Some("rig: every length 0 to 10 m".into());
        }
        if let Some(why) = self.kick.problem() {
            return Some(why);
        }
        let shares = [
            self.flinch.pace,
            self.recoil.side_share,
            self.ragdoll.push.min(1.0),
            self.health.down_hp / self.health.hp,
        ];
        for load in [
            Load::Ball,
            Load::Ap,
            Load::Hollow,
            Load::Subsonic,
            Load::Slug,
            Load::Buck,
        ] {
            if !self.loads.contains_key(&load) {
                return Some(format!("loads: {load:?} missing"));
            }
        }
        let shares = shares
            .into_iter()
            .chain(self.rounds.values().map(|x| x.through_body));
        let shares = shares.chain(self.armour.values().flat_map(|a| [a.blunt, a.through]));
        if shares.into_iter().any(|s| !(0.0..=1.0).contains(&s)) {
            return Some("a share past 0 to 1".into());
        }
        let m = self.moves;
        if !(m.accel_s > 0.0 && m.creep_mps > 0.0 && m.walk_mps > 0.0 && m.run_mps > 0.0) {
            return Some("moves: accel_s and the paces above 0".into());
        }
        if !(self.recoil.stiffness > 0.0 && self.recoil.damping > 0.0) {
            return Some("recoil: the spring above 0".into());
        }
        None
    }
}

/// A sprint's wind: how long it lasts from full, and how long it takes to
/// come back (s).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct MoveRule {
    pub sprint_s: f32,
    pub wind_s: f32,
    /// How long a body takes to reach its pace (s), and the paces (m/s).
    pub accel_s: f32,
    pub creep_mps: f32,
    pub walk_mps: f32,
    pub run_mps: f32,
}
