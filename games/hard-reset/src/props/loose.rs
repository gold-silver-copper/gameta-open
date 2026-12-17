//! Upright compound bodies. Metres, seconds, kg; yaw is about -Y, as in
//! Prop::blocks. Only collision candidates use an enclosing axis-aligned box.
use super::bounds;
use crate::api::{Block, Kind, Mat, Prop};
use crate::audio::{Cue, Note, surface};
use crate::mechanisms::{contact, extent, turns_into};
use crate::sim::{DT, Sim};
use crate::space::{Space, WIDTH};
use glam::{Vec3, vec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use surf::body::{metres, units};

const SKIN: f32 = 0.0004;
const MAX_SPIN: f32 = 6.0;

#[derive(Clone, Default, Serialize, Deserialize)]
pub(crate) struct Dynamics {
    pub(super) grip: f32,
    spin: BTreeMap<u32, f32>,
}

fn loose(p: &Prop) -> bool {
    !p.broken && matches!(p.kind, Kind::Loose | Kind::Breakable)
}

impl Dynamics {
    pub(crate) fn sanitize(&mut self, props: &[Prop]) {
        if !self.grip.is_finite() {
            self.grip = 0.0;
        }
        if self.spin.len() > props.len() {
            self.spin.clear();
        }
        self.spin.retain(|id, rate| {
            rate.abs() <= MAX_SPIN && props.iter().any(|p| p.id == *id && loose(p))
        });
    }

    fn rate(&self, id: u32) -> f32 {
        self.spin.get(&id).copied().unwrap_or_default()
    }

    pub(super) fn set(&mut self, id: u32, rate: f32) {
        if rate.abs() > 0.01 {
            self.spin.insert(id, rate.clamp(-MAX_SPIN, MAX_SPIN));
        } else {
            self.spin.remove(&id);
        }
    }
}

#[derive(Clone, Copy)]
struct Contact {
    fraction: f32,
    normal: Vec3,
    point: Vec3,
    id: u32,
    mat: Mat,
}

// Approximate the centre of the contact patch in the tangent plane. A
// centred impact has zero lever arm; clipping a corner has a large one.
fn patch(a: Block, b: Block) -> Vec3 {
    let lo = (a.center - extent(a)).max(b.center - extent(b));
    let hi = (a.center + extent(a)).min(b.center + extent(b));
    (lo + hi) * 0.5
}

fn cast(space: &Space, p: &Prop, step: Vec3, player: Option<Block>) -> Option<Contact> {
    let mut first: Option<Contact> = None;
    let (lo, hi) = bounds(p);
    let pad = Vec3::splat(0.003);
    let start = p.pos.min(p.pos + step) + lo - pad;
    let end = p.pos.max(p.pos + step) + hi + pad;
    let mut test = |id, b: Block| {
        let e = extent(b);
        if (b.center + e).cmplt(start).any() || (b.center - e).cmpgt(end).any() {
            return false;
        }
        for mut a in p.blocks().filter(|b| b.solid) {
            let Some((fraction, normal)) = contact(a, step, b) else {
                continue;
            };
            if step.dot(normal) >= -1e-8 || first.is_some_and(|old| old.fraction <= fraction) {
                continue;
            }
            a.center += step * fraction;
            first = Some(Contact {
                fraction,
                normal,
                point: patch(a, b),
                id,
                mat: b.mat,
            });
        }
        false
    };
    if let Some(body) = player {
        test(0, body);
    }
    space.candidates(start, end, p.id, test);
    first
}

fn can_turn(space: &Space, p: &Prop, turn: f32, player: Block) -> bool {
    for a in p.blocks().filter(|b| b.solid) {
        let radius = a.center.distance(p.pos) + a.half.length();
        let e = extent(a) + vec3(1.0, 0.0, 1.0) * radius * turn.abs() + Vec3::splat(SKIN);
        let blocked = |b| turns_into(a, p.pos, turn, b);
        if blocked(player) || space.candidates(a.center - e, a.center + e, p.id, |_, b| blocked(b))
        {
            return false;
        }
    }
    true
}

// Inverse effective mass at the impact. Estimate yaw inertia from the
// footprint about the authored pivot (including offset parts).
#[derive(Default)]
struct Arm {
    inverse: f32,
    lever: f32,
    angular: f32,
    velocity: f32,
}

impl Arm {
    fn new(p: &Prop, spin: f32, hit: Contact) -> Self {
        let inverse = p.mass.max(0.1).recip();
        let lever = (hit.point - p.pos).cross(hit.normal).dot(Vec3::NEG_Y);
        let radius_sq = p.blocks().filter(|b| b.solid).fold(0.0_f32, |r, b| {
            let d = (b.center - p.pos).abs() + extent(b);
            r.max(d.x * d.x + d.z * d.z)
        });
        Self {
            inverse,
            lever,
            angular: inverse * 3.0 / radius_sq.max(0.01),
            velocity: p.vel.dot(hit.normal) + spin * lever,
        }
    }

    fn effective(&self) -> f32 {
        self.inverse + self.lever * self.lever * self.angular
    }

    fn push(&self, p: &mut Prop, state: &mut Dynamics, normal: Vec3, impulse: f32) {
        p.vel += normal * (impulse * self.inverse);
        if self.lever != 0.0 {
            state.set(p.id, state.rate(p.id) + self.angular * self.lever * impulse);
        }
    }
}

fn resolve(a: &mut Prop, b: Option<&mut Prop>, state: &mut Dynamics, hit: Contact) -> f32 {
    let n = hit.normal;
    let left = Arm::new(a, state.rate(a.id), hit);
    let right = b
        .as_deref()
        .map_or_else(Arm::default, |p| Arm::new(p, state.rate(p.id), hit));
    let speed = right.velocity - left.velocity;
    if speed <= 0.0 {
        return 0.0;
    }
    // Resting load passes through the stack to the ground, not into the
    // next body's velocity every frame. Never freeze a falling base.
    if n.y > 0.99 && speed < 0.45 && right.velocity.abs() < 0.01 {
        a.vel -= n * a.vel.dot(n);
        return speed;
    }
    let restitution = if speed > 1.7 { 0.21 } else { 0.0 };
    let impulse = (1.0 + restitution) * speed / (left.effective() + right.effective());
    left.push(a, state, n, impulse);
    if let Some(p) = b {
        right.push(p, state, n, -impulse);
    }
    speed
}

fn break_on_impact(p: &mut Prop, notes: &mut Vec<Note>) {
    if matches!(p.kind, Kind::Breakable) {
        p.broken = true;
        if notes.len() < 64 {
            notes.push(Note(Cue::Glass, p.pos, 0.75, 1.12));
        }
    }
}

impl Sim {
    pub(super) fn loose_props(&mut self, eye: Vec3, goal: Vec3, support: u32) {
        // Keep sleepers in bottom-first order. Check them at dispatch,
        // not here: a lower body can invalidate their support this tick.
        let mut order = std::mem::take(&mut self.loose_order);
        order.clear();
        for (i, p) in self.w.props.iter().enumerate().filter(|(_, p)| loose(p)) {
            let bottom = self
                .space
                .rest(i)
                .unwrap_or_else(|| p.pos.y + bounds(p).0.y);
            order.push((bottom, i));
        }
        order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for &(bottom, index) in &order {
            self.move_loose(index, bottom, eye, goal, support);
        }
        self.loose_order = order;
    }

    fn move_loose(&mut self, index: usize, bottom: f32, eye: Vec3, goal: Vec3, support: u32) {
        let h = self.w.hull_height(&self.mover) * 0.5;
        let feet = metres(self.mover.pos);
        let player = Block {
            center: feet + Vec3::Y * h,
            half: vec3(WIDTH, h, WIDTH),
            ..Block::default()
        };
        let Some((before, rest)) = self.w.props.split_at_mut_checked(index) else {
            return;
        };
        let Some((p, after)) = rest.split_first_mut() else {
            return;
        };
        if p.broken {
            return;
        }
        let old = (p.pos, p.yaw);
        let state = &mut self.w.dynamics;
        let riding = support == p.id;
        // Impulses and grabs need not change a pose before this turn.
        let idle = !riding
            && self.held != Some(p.id)
            && p.vel == Vec3::ZERO
            && state.rate(p.id) == 0.0
            && self.space.away_from_player(index, player);
        if idle && self.space.rest(index).is_some() {
            return;
        }
        self.space.set_rest(index, None);
        if self.held == Some(p.id) && (p.pos.distance(eye) > 6.0 || riding) {
            self.held = None;
        }
        let held = self.held == Some(p.id);
        if held {
            let (lo, hi) = bounds(p);
            let diff = goal - p.pos - (lo + hi) * 0.5;
            p.vel = p.vel.lerp(
                (diff * 11.0).clamp_length_max(14.0),
                0.17 / p.mass.sqrt().clamp(1.0, 4.0),
            );
            let angle = self.w.body.yaw + self.head + state.grip - p.yaw;
            let rate = (angle.sin().atan2(angle.cos()) * 11.0).clamp(-4.5, 4.5);
            state.set(p.id, rate);
        } else {
            p.vel.y -= 13.6 * DT;
        }
        let mut left = DT;
        let mut grounded = false;
        let mut stable = false;
        for _ in 0..4 {
            let step = p.vel * left;
            if step.length_squared() < 1e-12 {
                break;
            }
            let hit = cast(&self.space, p, step, (!riding).then_some(player));
            let fraction = hit.map_or(1.0, |hit| {
                (hit.fraction - SKIN / (-step.dot(hit.normal)).max(SKIN)).max(0.0)
            });
            let travel = step * fraction;
            if riding && travel != Vec3::ZERO {
                let trace = self.space.sweep(
                    metres(self.mover.pos),
                    travel,
                    vec3(-WIDTH, 0.0, -WIDTH),
                    vec3(WIDTH, h * 2.0, WIDTH),
                    p.id,
                );
                if trace.blocked || trace.inside {
                    p.vel = Vec3::ZERO;
                    break;
                }
                self.mover.pos += units(travel);
            }
            if let Some(v) = self.surface_velocity.get_mut(index) {
                *v += travel / DT;
            }
            p.pos += travel;
            let Some(hit) = hit else { break };
            left *= 1.0 - hit.fraction;
            let mut partner = if hit.id == 0 {
                None
            } else {
                before
                    .iter_mut()
                    .chain(after.iter_mut())
                    .find(|q| q.id == hit.id && loose(q))
            };
            let prior = partner.as_ref().map_or(Vec3::ZERO, |q| q.vel);
            stable =
                idle && hit.normal.y > 0.99999 && prior == Vec3::ZERO && state.rate(hit.id) == 0.0;
            let speed = resolve(p, partner.as_deref_mut(), state, hit);
            if partner.as_ref().is_some_and(|q| q.vel != prior) {
                self.space.wake_impulse(hit.id);
                stable = false;
            }
            grounded |= hit.normal.y > 0.6;
            if speed > 5.32 {
                break_on_impact(p, &mut self.notes);
                if let Some(q) = partner
                    && matches!(q.kind, Kind::Breakable)
                {
                    break_on_impact(q, &mut self.notes);
                    self.space.update(q);
                    if self.held == Some(q.id) {
                        self.held = None;
                    }
                }
            }
            if p.broken {
                if held {
                    self.held = None;
                }
                break;
            }
            if speed > 1.25 && self.notes.len() < 64 {
                self.notes.push(Note(
                    Cue::Bump,
                    hit.point,
                    (speed / 7.0).min(0.88),
                    surface(hit.mat),
                ));
            }
            // A moving partner may still lie ahead at its current pose.
            // Don't impart a second impulse or pass through it.
            if p.vel.dot(hit.normal) < -0.0001 {
                break;
            }
        }
        // Separate before turning so that a glancing rebound has room
        // to rotate. Use the player's updated pose if it rode along.
        if grounded && !held {
            p.vel.x *= 0.87;
            p.vel.z *= 0.87;
        }
        let rate = state.rate(p.id);
        if rate != 0.0 {
            let rider = Block {
                center: metres(self.mover.pos) + Vec3::Y * h,
                ..player
            };
            let turn = rate * DT;
            if !p.broken && can_turn(&self.space, p, turn, rider) {
                p.yaw += turn;
                state.set(p.id, rate * if grounded && !held { 0.89 } else { 0.99 });
            } else {
                state.set(p.id, 0.0);
            }
        }
        if p.vel.length_squared() < 0.0004 {
            p.vel = Vec3::ZERO;
        }
        if p.pos.y < -85.0 {
            p.pos = self
                .room
                .props
                .iter()
                .find(|x| x.id == p.id)
                .map_or(self.w.start + Vec3::Y, |x| x.pos);
            p.vel = Vec3::ZERO;
            state.set(p.id, 0.0);
        }
        if old != (p.pos, p.yaw) || p.broken {
            self.space.update(p);
        } else if stable && p.vel == Vec3::ZERO && state.rate(p.id) == 0.0 {
            self.space.set_rest(index, Some(bottom));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::arena;

    fn cube(id: u32, pos: Vec3) -> Prop {
        Prop {
            id,
            pos,
            mass: 1.0,
            parts: vec![Block {
                half: Vec3::splat(0.2),
                solid: true,
                ..Block::default()
            }],
            ..Prop::default()
        }
    }

    #[test]
    fn sweep_distinguishes_open_space_from_a_leg() {
        let mut sim = arena();
        let mut arch = cube(1, vec3(0.0, 1.0, -3.0));
        arch.parts = [-1.0, 1.0]
            .map(|x| Block {
                center: Vec3::X * x,
                half: vec3(0.08, 1.0, 0.08),
                solid: true,
                ..Block::default()
            })
            .to_vec();
        let mut mover = cube(2, arch.pos + Vec3::Z);
        mover.yaw = 0.6;
        sim.space.sync(&[arch]);
        let step = Vec3::NEG_Z * 2.0;
        assert!(cast(&sim.space, &mover, step, None).is_none());
        mover.pos.x += 1.0;
        assert!(cast(&sim.space, &mover, step, None).is_some());
    }

    #[test]
    fn off_centre_collision_transfers_momentum_and_induces_yaw() {
        let mut sim = arena();
        let mut a = cube(1, vec3(0.0, 2.0, -4.0));
        let mut b = cube(2, a.pos + vec3(0.44, 0.0, 0.14));
        a.vel = Vec3::X * 8.0;
        b.mass = 2.0;
        let incoming = a.mass * a.vel.x;
        sim.w.props = vec![b, a];
        sim.space.sync(&sim.w.props);
        sim.physics(0);
        let total: f32 = sim.w.props.iter().map(|p| p.mass * p.vel.x).sum();
        assert!((total - incoming).abs() < 0.001);
        assert!(sim.w.props.iter().all(|p| p.vel.x > 0.0));
        sim.physics(0);
        assert!(sim.w.props.iter().any(|p| p.yaw.abs() > 0.0));
    }

    #[test]
    fn moving_a_cached_base_wakes_the_stack_but_not_a_distant_sleeper() {
        let mut sim = arena();
        let base = vec3(0.0, 0.2, -3.0);
        sim.w.props = vec![
            cube(1, base),
            cube(2, base + Vec3::Y * 0.4),
            cube(3, base + Vec3::Y * 0.8),
            cube(4, base + Vec3::X * 6.0),
        ];
        sim.space.sync(&sim.w.props);
        for _ in 0..4 {
            sim.physics(0);
        }
        assert!((0..4).all(|i| sim.space.rest(i).is_some()));
        if let Some(p) = sim.w.props.first_mut() {
            p.pos.x -= 2.0;
            sim.space.update(p);
        }
        assert!(sim.space.rest(1).is_none());
        assert!(sim.space.rest(3).is_some());
        sim.physics(0);
        assert!(sim.w.props.iter().skip(1).take(2).all(|p| p.vel.y < 0.0));
        if let Some(p) = sim.w.props.last_mut() {
            p.vel.x = 2.0;
        }
        sim.physics(0);
        assert!(sim.w.props.last().is_some_and(|p| p.pos.x > 6.0));
    }

    #[test]
    fn a_prop_on_the_player_falls_as_soon_as_they_leave() {
        let mut sim = arena();
        let pos = sim.w.body.feet + Vec3::Y * (sim.w.hull_height(&sim.mover) + 0.2);
        sim.w.props.push(cube(1, pos));
        sim.space.sync(&sim.w.props);
        for _ in 0..4 {
            sim.physics(0);
        }
        assert!(sim.w.props.first().is_some_and(|p| p.vel == Vec3::ZERO));
        sim.place_player(sim.w.body.feet + Vec3::X * 2.0);
        sim.physics(0);
        assert!(sim.w.props.first().is_some_and(|p| p.vel.y < 0.0));
    }

    #[test]
    fn resting_stack_falls_together_the_tick_its_support_is_removed() {
        let mut sim = arena();
        for id in (1..=3).rev() {
            sim.w
                .props
                .push(cube(id, vec3(0.0, id as f32 * 0.4 - 0.2, -3.0)));
        }
        sim.space.sync(&sim.w.props);
        for _ in 0..10 {
            sim.physics(0);
        }
        assert!(sim.w.props.iter().all(|p| p.vel == Vec3::ZERO));
        sim.w.props.retain(|p| p.id != 1);
        sim.space.sync(&sim.w.props);
        sim.physics(0);
        assert!(sim.w.props.iter().all(|p| p.vel.y < 0.0));
    }
}
