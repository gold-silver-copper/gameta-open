//! The great churches, as kinds: each stands in the middle of its lot,
//! its west front to the street, set back for its steps.

use super::{Built, Lot, Place};
use glam::{Vec2, Vec3};
use gothic::church::{self, Plan};
use gothic::stone::Builder;
use std::f32::consts::FRAC_PI_2;

/// The ground the largest cathedral covers, the largest minster, and
/// the largest parish church.
pub const CATHEDRAL: Vec2 = Vec2::new(104.0, 188.0);
pub const MINSTER: Vec2 = Vec2::new(80.0, 134.0);
pub const PARISH: Vec2 = Vec2::new(44.0, 78.0);
/// From the street to the west front: room for the steps.
const SETBACK: f32 = 6.0;

pub(crate) fn raise(plan: &Plan, lot: &Lot) -> Built {
    let mut b = Builder::default();
    church::build(&mut b, plan);
    let mut built = Built::from(b);
    built.doors = plan.doors();
    built.rooms = plan.rooms();
    // The church lies along its own x, its front facing -x: a quarter turn.
    built.placed(Place::new(
        FRAC_PI_2,
        Vec3::new(lot.size.x * 0.5, 0.0, SETBACK + plan.porch()),
    ))
}

/// The ground a church of `plan` covers: across its widest reach, and
/// from the street (its steps' room) to its east end.
pub fn ground(plan: &Plan) -> Vec2 {
    Vec2::new(plan.reach() * 2.0, SETBACK + plan.length())
}

pub fn cathedral(lot: &Lot) -> Built {
    raise(&Plan::cathedral(lot.seed as u32), lot)
}

pub fn minster(lot: &Lot) -> Built {
    raise(&Plan::minster(lot.seed as u32), lot)
}

pub fn parish(lot: &Lot) -> Built {
    raise(&Plan::parish(lot.seed as u32), lot)
}

/// What the great church of `kind` and `seed` is, in words.
#[cfg(test)]
pub fn sort(kind: super::Kind, seed: u64) -> String {
    plan(kind, seed).map_or_else(String::new, |p| p.sort())
}

/// Where the nave of a church of `kind` and `seed` runs on its lot, in
/// metres from the street: its west front, the crossing's start and end,
/// and the length of a bay.
pub fn nave_on_lot(kind: super::Kind, seed: u64) -> Option<(f32, f32, f32, f32)> {
    let plan = plan(kind, seed)?;
    let front = SETBACK + plan.porch();
    let (c0, c1) = plan.crossing();
    Some((front, front + c0, front + c1, plan.bay))
}

/// The plan of a church of `kind` and `seed`, if it is a church of this generator.
pub fn plan(kind: super::Kind, seed: u64) -> Option<Plan> {
    match kind {
        super::Kind::Cathedral => Some(Plan::cathedral(seed as u32)),
        super::Kind::Minster => Some(Plan::minster(seed as u32)),
        super::Kind::ParishChurch => Some(Plan::parish(seed as u32)),
        _ => None,
    }
}
