//! The starling murmuration (copied from murmur): thousands of boids on a
//! spatial hash, carried by the world's own air, and frightened by hunters.
//!
//! Each bird follows Reynolds' three rules (separation, alignment, cohesion)
//! with its seven nearest neighbours, the topological rule measured in real
//! starling flocks. Fear spreads from bird to bird as an excitable medium, so
//! an attack sends a dark wave rolling across the cloud.

use crate::world::World;
use glam::{Vec3, vec3};
use seed::Rng;

/// How many nearest neighbours a bird watches.
pub const NEIGHBOURS: usize = 7;
/// Birds farther than this are not neighbours, however few there are.
const SIGHT: f32 = 5.0;
/// Hash cell size: one cell per sight radius, so 27 cells cover a sphere.
const CELL: f32 = SIGHT;
const BUCKETS: usize = 8192;
/// Steering weights (per second squared).
const W_SEPARATE: f32 = 26.0;
const W_ALIGN: f32 = 2.6;
const W_COHERE: f32 = 0.9;
const W_FLOW: f32 = 1.1;
const W_FEAR: f32 = 60.0;
const SEPARATION: f32 = 2.6;
/// A neighbour this frightened frightens a resting bird.
const EXCITE: f32 = 0.55;
pub const CRUISE: f32 = 11.0;
const MIN_SPEED: f32 = 7.0;
const MAX_SPEED: f32 = 15.0;
const PANIC_SPEED: f32 = 21.0;
const GRAVITY: f32 = 9.8;
/// How far below and above home the flock may wander.
pub const FLOOR: f32 = 40.0;
pub const CEILING: f32 = 60.0;

#[derive(Clone, Copy)]
pub struct Boid {
    pub p: Vec3,
    pub v: Vec3,
    /// Fear, 0..1. Spreads to neighbours while above `EXCITE`.
    pub alarm: f32,
    /// Seconds left before this bird can be frightened again.
    pub rest: f32,
    /// Wingbeat phase, radians.
    pub phase: f32,
    /// Bank angle, radians: from the turn it is flying (coordinated turn).
    pub bank: f32,
    /// Neighbours within a few metres last step: how hidden it is in the crowd.
    pub crowd: u8,
    pub id: u32,
}

pub fn random_unit(rng: &mut Rng) -> Vec3 {
    loop {
        let p = vec3(
            rng.range(-1.0, 1.0),
            rng.range(-1.0, 1.0),
            rng.range(-1.0, 1.0),
        );
        let l = p.dot(p);
        if l > 0.01 && l <= 1.0 {
            return p.normalize_or_zero();
        }
    }
}

/// Something the birds fear: where it is, and where they expect it to be.
#[derive(Clone, Copy)]
pub struct Threat {
    pub p: Vec3,
    /// Where the flock's mind expects this hunter to be soon.
    pub ghost: Vec3,
    /// Birds within this distance of the hunter's path flee and raise the alarm.
    pub radius: f32,
}

/// A spatial hash: every bird filed under its cell, counting-sorted, so a
/// neighbour search looks at 27 small lists instead of every bird.
#[derive(Default)]
struct Grid {
    start: Vec<u32>,
    items: Vec<u32>,
    keys: Vec<u32>,
}

fn cell_of(p: Vec3) -> (i32, i32, i32) {
    (
        (p.x / CELL).floor() as i32,
        (p.y / CELL).floor() as i32,
        (p.z / CELL).floor() as i32,
    )
}

fn bucket(c: (i32, i32, i32)) -> usize {
    let h = (c.0 as u32).wrapping_mul(73_856_093)
        ^ (c.1 as u32).wrapping_mul(19_349_663)
        ^ (c.2 as u32).wrapping_mul(83_492_791);
    h as usize % BUCKETS
}

impl Grid {
    fn build(&mut self, boids: &[Boid]) {
        self.start.clear();
        self.start.resize(BUCKETS + 1, 0);
        self.keys.clear();
        for b in boids {
            let k = bucket(cell_of(b.p));
            self.keys.push(k as u32);
            if let Some(s) = self.start.get_mut(k + 1) {
                *s += 1;
            }
        }
        for i in 1..self.start.len() {
            let before = self.start.get(i - 1).copied().unwrap_or(0);
            if let Some(s) = self.start.get_mut(i) {
                *s += before;
            }
        }
        self.items.clear();
        self.items.resize(boids.len(), 0);
        let mut fill: Vec<u32> = self.start.clone();
        for (i, k) in self.keys.iter().enumerate() {
            if let Some(slot) = fill.get_mut(*k as usize)
                && let Some(item) = self.items.get_mut(*slot as usize)
            {
                *item = i as u32;
                *slot += 1;
            }
        }
    }

    /// Calls `f` with every bird in the 27 cells around `p` (a hash collision
    /// can repeat one; callers tolerate that).
    fn near(&self, p: Vec3, mut f: impl FnMut(usize)) {
        let c = cell_of(p);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let b = bucket((c.0 + dx, c.1 + dy, c.2 + dz));
                    let (Some(&a), Some(&z)) = (self.start.get(b), self.start.get(b + 1)) else {
                        continue;
                    };
                    for &i in self.items.get(a as usize..z as usize).unwrap_or(&[]) {
                        f(i as usize);
                    }
                }
            }
        }
    }
}

pub struct Flock {
    pub boids: Vec<Boid>,
    grid: Grid,
    steer: Vec<Vec3>,
    /// The centre the flock circles over; it wanders slowly.
    pub home: Vec3,
    /// How far the flock spreads before it is pulled back in.
    pub reach: f32,
    /// True when the flock is pouring down to roost.
    pub roosting: bool,
    pub t: f32,
    /// Optional places to gather at (one per bird, by index): the intro's
    /// lettering. `shape_pull` 0..1 blends from flocking to the shape.
    pub shape: Vec<Vec3>,
    pub shape_pull: f32,
}

impl Flock {
    pub fn new(seed: u64, count: usize, home: Vec3) -> Flock {
        let mut rng = Rng::new(seed ^ 0xF10C);
        let reach = 10.0 + (count as f32).cbrt() * 3.2;
        let heading = random_unit(&mut rng);
        let heading = vec3(heading.x, 0.0, heading.z).normalize_or_zero();
        let boids = (0..count)
            .map(|i| {
                let off = random_unit(&mut rng) * (reach * rng.unit().cbrt());
                Boid {
                    p: home + vec3(off.x, off.y * 0.4, off.z),
                    v: heading * CRUISE + random_unit(&mut rng) * 1.5,
                    alarm: 0.0,
                    rest: 0.0,
                    phase: rng.range(0.0, std::f32::consts::TAU),
                    bank: 0.0,
                    crowd: 0,
                    id: i as u32,
                }
            })
            .collect();
        Flock {
            boids,
            grid: Grid::default(),
            steer: Vec::new(),
            home,
            reach,
            roosting: false,
            t: 0.0,
            shape: Vec::new(),
            shape_pull: 0.0,
        }
    }

    /// One step of `dt` seconds. `threats` are the hunters in the sky.
    pub fn step(&mut self, dt: f32, world: &World, threats: &[Threat]) {
        self.t += dt;
        self.grid.build(&self.boids);
        self.steer.clear();
        self.steer.resize(self.boids.len(), vec3(0.0, 0.0, 0.0));
        let mut new_alarm = vec![0.0f32; self.boids.len()];
        let boids = &self.boids;
        let grid = &self.grid;
        let home = self.home;
        let reach = self.reach;
        let roosting = self.roosting;
        let mut crowds = vec![0u8; boids.len()];
        let shape = &self.shape;
        let pull = self.shape_pull.clamp(0.0, 1.0);
        for (i, ((me, steer), (alarm_out, crowd_out))) in boids
            .iter()
            .zip(self.steer.iter_mut())
            .zip(new_alarm.iter_mut().zip(crowds.iter_mut()))
            .enumerate()
        {
            // The seven nearest, by insertion into a tiny sorted list.
            let mut near = [(f32::MAX, usize::MAX); NEIGHBOURS];
            let mut crowd = 0u32;
            grid.near(me.p, |j| {
                if j == i {
                    return;
                }
                let Some(other) = boids.get(j) else { return };
                let d = other.p - me.p;
                let d2 = d.dot(d);
                if d2 > SIGHT * SIGHT {
                    return;
                }
                if d2 < 9.0 {
                    crowd += 1;
                }
                if near.iter().any(|n| n.1 == j) {
                    return;
                }
                let mut k = NEIGHBOURS;
                while k > 0 && near.get(k - 1).is_some_and(|n| n.0 > d2) {
                    k -= 1;
                }
                if k < NEIGHBOURS {
                    near.copy_within(k..NEIGHBOURS - 1, k + 1);
                    if let Some(slot) = near.get_mut(k) {
                        *slot = (d2, j);
                    }
                }
            });
            *crowd_out = crowd.min(255) as u8;
            let mut separate = vec3(0.0, 0.0, 0.0);
            let mut heading = vec3(0.0, 0.0, 0.0);
            let mut centre = vec3(0.0, 0.0, 0.0);
            let mut count = 0.0;
            let mut loudest = 0.0f32;
            for &(d2, j) in near.iter().filter(|n| n.1 != usize::MAX) {
                let Some(other) = boids.get(j) else { continue };
                let d = me.p - other.p;
                if d2 < SEPARATION * SEPARATION && d2 > 1e-6 {
                    separate += d * (1.0 / d2);
                }
                heading += other.v;
                centre += other.p;
                count += 1.0;
                loudest = loudest.max(other.alarm);
            }
            let mut a = vec3(0.0, 0.0, 0.0);
            if count > 0.0 {
                let inv = 1.0 / count;
                a += separate * W_SEPARATE;
                a += (heading * inv - me.v) * W_ALIGN;
                a += (centre * inv - me.p) * W_COHERE;
            }
            // Ride the curl-noise wind: steer toward its velocity at cruise.
            let flow = world.air(me.p);
            let wish = (me.v.normalize_or_zero() * CRUISE + flow) - me.v;
            a += wish * W_FLOW;
            // The flock's home: a soft wall around it, flatter than tall.
            let to_home = home - me.p;
            let flat = vec3(to_home.x, to_home.y * 2.2, to_home.z);
            let dist = flat.length();
            if roosting {
                a = a + to_home.normalize_or_zero() * 9.0 + vec3(0.0, -6.0, 0.0);
            } else if dist > reach {
                a += flat.normalize_or_zero() * ((dist - reach) * 0.35).min(14.0);
            }
            if !roosting {
                if me.p.y < home.y - FLOOR {
                    a.y += (home.y - FLOOR - me.p.y) * 1.2;
                }
                if me.p.y > home.y + CEILING {
                    a.y -= (me.p.y - home.y - CEILING) * 1.2;
                }
            }
            // Fear: flee the nearest point of the hunter's expected path.
            let mut fear = 0.0f32;
            for th in threats {
                let q = closest_on_segment(me.p, th.p, th.ghost);
                let away = me.p - q;
                let d = away.length();
                if d < th.radius && d > 1e-3 {
                    let k = 1.0 - d / th.radius;
                    a += away * (W_FEAR * k / d);
                    fear = fear.max(k);
                }
            }
            // Fear spreads: an excitable medium. A resting bird next to a
            // frightened one is excited within a few hundredths of a second,
            // then cannot be excited again until it has rested.
            let mut alarm = me.alarm;
            if me.rest <= 0.0 {
                let relay: f32 = if loudest > EXCITE { 1.0 } else { 0.0 };
                let drive = relay.max(fear * 1.6).min(1.0);
                if drive > alarm {
                    alarm += (drive - alarm) * (dt * 14.0).min(1.0);
                }
            } else {
                alarm -= dt * 1.1;
            }
            // A frightened bird jinks: a hard turn to its own side.
            if alarm > 0.3 {
                let side = me.v.cross(Vec3::Y).normalize_or_zero();
                let sign = if me.id % 2 == 0 { 1.0 } else { -1.0 };
                a += side * (sign * alarm * 5.0);
            }
            *alarm_out = alarm.clamp(0.0, 1.0);
            if pull > 0.0
                && let Some(&goal) = shape.get(i)
            {
                // A critically damped spring to its place in the shape.
                let spring = (goal - me.p) * 10.0 - me.v * 6.0;
                a = a * (1.0 - pull) + spring * pull + separate * (W_SEPARATE * 0.3 * pull);
            }
            *steer = a;
        }
        let floor_speed = MIN_SPEED * (1.0 - self.shape_pull.clamp(0.0, 1.0));
        for ((b, a), (alarm, crowd)) in self
            .boids
            .iter_mut()
            .zip(&self.steer)
            .zip(new_alarm.iter().zip(&crowds))
        {
            let v0 = b.v;
            let mut v = b.v + *a * dt;
            let top = MAX_SPEED + (PANIC_SPEED - MAX_SPEED) * b.alarm + self.shape_pull * 30.0;
            let s = v.length();
            if s > top {
                v *= top / s;
            } else if s < floor_speed && s > 1e-4 {
                v *= floor_speed / s;
            }
            // Coordinated turn: bank so lift balances the sideways
            // acceleration, tan(bank) = a_side / g.
            let side = v.cross(Vec3::Y).normalize_or_zero();
            let a_side = (v - v0).dot(side) / dt.max(1e-4);
            let want = (a_side / GRAVITY).atan();
            b.bank += (want - b.bank) * (dt * 8.0).min(1.0);
            b.v = v;
            b.p += v * dt;
            let was = b.alarm;
            b.alarm = *alarm;
            if b.rest > 0.0 {
                b.rest -= dt;
            } else if b.alarm > 0.9 && was <= 0.9 {
                b.rest = 1.6;
            }
            b.crowd = *crowd;
            b.phase += dt * (13.0 + b.alarm * 9.0);
            if b.phase > std::f32::consts::TAU {
                b.phase -= std::f32::consts::TAU;
            }
        }
        if roosting {
            self.boids.retain(|b| b.p.y > 0.5);
        }
    }
}

pub fn closest_on_segment(p: Vec3, a: Vec3, b: Vec3) -> Vec3 {
    let ab = b - a;
    let l2 = ab.dot(ab);
    if l2 < 1e-6 {
        return a;
    }
    let t = ((p - a).dot(ab) / l2).clamp(0.0, 1.0);
    a + ab * t
}
