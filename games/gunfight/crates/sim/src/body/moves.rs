//! Leaning and vaulting, the walk's two other ways of moving a body.
//!
//! A lean takes the torso and the head over sideways round a corner while
//! the feet stay put: as far as `LEAN_M` at the shoulders, going over in
//! `LEAN_S`, stopped where the shoulders would meet the still matter, and
//! back upright when the intent lets go. Sight, the gun and the matter a
//! round meets all follow the posed body, so a lean shows as much of a
//! body as it shows of the world.
//!
//! A vault carries a body over low matter (a low wall, sandbags, a sill)
//! it walks into while its intent asks: the walking grid says what is low
//! (`nav::Cell::Low`) and how high its top is; the body sets off only if
//! its torso has room on the far side within `ACROSS_M`, and goes up over
//! the top and down again along an arc in `VAULT_S`, turning toward its
//! aim all the while.

use std::f32::consts::PI;

use glam::{Vec2, Vec3};
use seed::num::smoothstep;
use voxphys::matter::Object;

use super::{
    Person,
    walk::{Around, clear},
};
use crate::{event::Event, ids::PersonId, nav::Cell, world::STEP_S};

/// How far the shoulders go over sideways at a full lean (m), and how long
/// going over takes (s).
pub const LEAN_M: f32 = 0.32;
const LEAN_S: f32 = 0.25;
/// The heights a lean's shoulders and head are kept clear between (m
/// above the feet), and how far round their middle (m).
const LEAN_BAND_M: [f32; 2] = [1.1, 1.75];
const SHOULDERS_M: f32 = 0.2;
/// How near ahead the low matter must start (m from the body's middle),
/// how far past its near face the far side may be at most, and how far a
/// vault takes (s).
const REACH_M: f32 = 0.7;
const ACROSS_M: f32 = 1.4;
const VAULT_S: f32 = 0.7;
/// How far over the top the feet go (m).
const CLEAR_M: f32 = 0.06;
/// The steps the way ahead is felt at (m).
const PROBE_M: f32 = 0.05;

/// A body going over low matter: from where, to where, how high its feet
/// go at the middle (m over its floor), how long it has been at it (s).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Vault {
    pub from: Vec2,
    pub to: Vec2,
    pub floor: f32,
    pub lift: f32,
    pub elapsed_s: f32,
}

impl Vault {
    /// How far through it is (0 to 1).
    pub fn share(&self) -> f32 {
        (self.elapsed_s / VAULT_S).clamp(0.0, 1.0)
    }

    /// Where the body stands at share `s`: across eased, up and down along
    /// a half sine (the feet over the top at the middle).
    fn at(&self, s: f32) -> Vec3 {
        let across = smoothstep(0.0, 1.0, s);
        let up = (PI * s).sin().max(0.0);
        self.from
            .lerp(self.to, across)
            .extend(self.floor + self.lift * up)
    }
}

/// The lean sideways `p` is at (m, to its right), brought toward what its
/// intent asks as far as the still matter lets its shoulders go.
pub fn lean(p: &mut Person, still: &Object) {
    let want = p.intent.lean.clamp(-1.0, 1.0) * LEAN_M;
    let next = p.lean + (want - p.lean).clamp(-LEAN_M / LEAN_S * STEP_S, LEAN_M / LEAN_S * STEP_S);
    let right = Vec2::from_angle(p.facing).perp() * -1.0;
    let room = |lean: f32| {
        let at = p.at.truncate() + right * lean;
        let band = (p.at.z + LEAN_BAND_M[0], p.at.z + LEAN_BAND_M[1]);
        Around::read(still, at, SHOULDERS_M, band, SHOULDERS_M).free(at)
    };
    // Going over stops at a wall; coming back upright never does.
    if next.abs() <= p.lean.abs() || room(next) {
        p.lean = next;
    }
}

/// The vault `p` would set off on now along `dir` (a unit vector), if low
/// matter starts within reach ahead and its torso has room past it.
pub fn begin(p: &Person, still: &Object, nav: &crate::nav::Nav, dir: Vec2) -> Option<Vault> {
    let from = p.at.truncate();
    let probe = |d: f32| from + dir * d;
    let steps = |a: f32, b: f32| {
        (0..)
            .map(move |i| a + i as f32 * PROBE_M)
            .take_while(move |d| *d <= b)
    };
    let near = steps(0.0, REACH_M).find(|d| nav.cell(probe(*d)) == Cell::Low)?;
    let mut top = 0.0f32;
    for d in steps(near, near + ACROSS_M) {
        let q = probe(d);
        match nav.cell(q) {
            Cell::Low => top = top.max(nav.top_m(q)),
            Cell::Blocked => return None,
            Cell::Open if clear(still, q, p.at.z) => {
                return Some(Vault {
                    from,
                    to: q,
                    floor: p.at.z,
                    lift: top + CLEAR_M,
                    elapsed_s: 0.0,
                });
            }
            Cell::Open => {}
        }
    }
    None
}

/// One step of `p`'s vault: carried along its arc, and set down at its
/// end (a footstep as it lands).
pub fn carry(id: PersonId, p: &mut Person, events: &mut Vec<Event>) {
    let Some(v) = &mut p.vault else { return };
    let takeoff = v.elapsed_s == 0.0;
    let before = v.at(v.share());
    v.elapsed_s += STEP_S;
    if takeoff {
        events.push(Event::Footstep { by: id, at: p.at });
    }
    let s = v.share();
    let now = v.at(s);
    p.velocity = (now - before).truncate() / STEP_S;
    p.at = now;
    if s >= 1.0 {
        p.at.z = v.floor;
        p.vault = None;
        events.push(Event::Footstep { by: id, at: p.at });
    }
}
