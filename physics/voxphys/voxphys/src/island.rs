//! Islands and sleep (`docs/engine.md` §6; Catto, "Simulation
//! Islands", 2023): bodies touching are one island, and an island all of
//! whose bodies have stayed slow long enough sleeps: its velocities
//! nought, not integrated, its pairs with still matter and with other
//! sleepers not tested. It wakes when an awake body meets it, when it is
//! written to (an impulse, a velocity, a pose), or when its matter, or
//! matter it rests on, is edited.
//!
//! Islands are found again each step from the step's contacts (merged as
//! they touch, split as soon as they part), in body order; a sleeping
//! island is kept as its group, woken whole.

use glam::Vec3;

use crate::{BodyId, Found, Key, Kind, Owner, Physics};

/// The speed under which a body counts as still, its fastest point's (its
/// middle's speed and its turn's at its farthest matter: m/s), in its
/// velocity and in how far it moved over the step (what moves it without
/// motion, the contacts' push out, is no rest either), and how long an
/// island must stay so to sleep (s): Box2D v3's
/// (`b2_defaultSleepThreshold` and `b2_timeToSleep`). An older engine's 0.15 m/s and 0.15 rad/s apart
/// put a crate dropped on its edge to sleep while it still tipped
/// (measured). The defaults of `Rates::sleep_mm_s` and
/// `Rates::sleep_after_ms`.
pub(crate) const SLEEP_MM_S: u32 = 50;
pub(crate) const SLEEP_AFTER_MS: u32 = 500;

/// Union-find over the bodies, smallest index the root.
pub(crate) fn root(parent: &mut [usize], mut i: usize) -> usize {
    while let Some(&p) = parent.get(i) {
        if p == i {
            break;
        }
        let up = parent.get(p).copied().unwrap_or(p);
        if let Some(at) = parent.get_mut(i) {
            *at = up;
        }
        i = p;
    }
    i
}

pub(crate) fn join(parent: &mut [usize], a: usize, b: usize) {
    let (ra, rb) = (root(parent, a), root(parent, b));
    let (lo, hi) = (ra.min(rb), ra.max(rb));
    if let Some(at) = parent.get_mut(hi) {
        *at = lo;
    }
}

impl<K: Key> Physics<K> {
    /// Wakes `id`'s sleeping group.
    pub(crate) fn wake(&mut self, id: BodyId) {
        let Some(group) = self.bodies.get(id.0 as usize).and_then(|b| b.asleep) else {
            return;
        };
        for b in self.bodies.iter_mut().filter(|b| b.asleep == Some(group)) {
            b.asleep = None;
            b.still_s = 0.0;
        }
    }

    /// Wakes the sleepers with a contact kept against `owner`: all of them
    /// if `places` is empty (its matter moved or changed throughout), else
    /// those within `reach` (m) of one of `places` (the world).
    pub(crate) fn wake_touching(&mut self, owner: crate::Owner, places: &[Vec3], reach: f32) {
        let mut woken = Vec::new();
        for (a, b) in self.kept.keys() {
            let other = if *b == owner {
                Owner::Body(*a)
            } else if owner == Owner::Body(*a) {
                *b
            } else {
                continue;
            };
            let Owner::Body(id) = other else { continue };
            let near = places.is_empty()
                || self.bounds(id, reach).is_some_and(|(lo, hi)| {
                    places
                        .iter()
                        .any(|p| p.cmpge(lo).all() && p.cmple(hi).all())
                });
            if near {
                woken.push(id);
            }
        }
        for id in woken {
            self.wake(id);
        }
    }

    /// Whether body `id` is kinematic and moving: what stirs what it meets
    /// or is joined to.
    fn moving_kinematic(&self, id: BodyId) -> bool {
        self.body(id).is_some_and(|b| {
            b.kind == Kind::Kinematic && (b.linear != Vec3::ZERO || b.angular != Vec3::ZERO)
        })
    }

    /// Wakes the sleepers joined to a moving kinematic body (a posed hand
    /// dragging what it holds), as one meeting it is woken.
    pub(crate) fn wake_dragged(&mut self) {
        let woken: Vec<BodyId> = self
            .joints
            .iter()
            .filter(|j| j.alive)
            .filter_map(|j| {
                let Owner::Body(b) = j.b else { return None };
                if self.moving_kinematic(j.a) {
                    Some(b)
                } else {
                    self.moving_kinematic(b).then_some(j.a)
                }
            })
            .collect();
        for id in woken {
            self.wake(id);
        }
    }

    /// Each awake body's still time advanced, and each island all still
    /// long enough put to sleep.
    pub(crate) fn sleep(&mut self, found: &[Found], dt: f32) {
        if !self
            .bodies
            .iter()
            .any(|b| b.alive && b.kind == Kind::Dynamic && b.asleep.is_none())
        {
            return;
        }
        let n = self.bodies.len();
        let mut parent: Vec<usize> = (0..n).collect();
        let mut stirred = vec![false; n];
        // (What touches or is joined to a moving kinematic body is stirred.)
        let mut stir = |a: BodyId, b: BodyId| {
            for (x, y) in [(a, b), (b, a)] {
                if self.moving_kinematic(y)
                    && let Some(s) = stirred.get_mut(x.0 as usize)
                {
                    *s = true;
                }
            }
        };
        for f in found.iter().filter(|f| !f.patches.is_empty()) {
            let Owner::Body(b) = f.b else { continue };
            let dynamic = |id: BodyId| self.body(id).is_some_and(|x| x.kind == Kind::Dynamic);
            if dynamic(f.a) && dynamic(b) {
                join(&mut parent, f.a.0 as usize, b.0 as usize);
            }
            stir(f.a, b);
        }
        for j in self.joints.iter().filter(|j| j.alive) {
            let Owner::Body(b) = j.b else { continue };
            join(&mut parent, j.a.0 as usize, b.0 as usize);
            stir(j.a, b);
        }
        let sleep_speed = self.rates.sleep_mm_s as f32 / 1e3;
        let sleep_after = self.rates.sleep_after_ms as f32 / 1e3;
        let mut least = vec![f32::INFINITY; n];
        for (i, b) in self.bodies.iter_mut().enumerate() {
            if !b.alive || b.kind != Kind::Dynamic || b.asleep.is_some() {
                continue;
            }
            let speed = b.linear.length() + b.angular.length() * b.reach;
            let slow = speed.max(b.moved / dt) < sleep_speed;
            b.still_s = if slow && !stirred.get(i).copied().unwrap_or(false) {
                b.still_s + dt
            } else {
                0.0
            };
            let r = root(&mut parent, i);
            if let Some(l) = least.get_mut(r) {
                *l = l.min(b.still_s);
            }
        }
        let mut groups: Vec<(usize, u32)> = Vec::new();
        for i in 0..n {
            let r = root(&mut parent, i);
            let Some(b) = self.bodies.get(i) else {
                continue;
            };
            if !b.alive || b.kind != Kind::Dynamic || b.asleep.is_some() {
                continue;
            }
            if least.get(r).is_some_and(|l| *l >= sleep_after) {
                let group = match groups.iter().find(|(x, _)| *x == r) {
                    Some((_, g)) => *g,
                    None => {
                        self.groups = self.groups.wrapping_add(1);
                        groups.push((r, self.groups));
                        self.groups
                    }
                };
                if let Some(b) = self.bodies.get_mut(i) {
                    b.asleep = Some(group);
                    b.linear = Vec3::ZERO;
                    b.angular = Vec3::ZERO;
                }
            }
        }
    }
}
