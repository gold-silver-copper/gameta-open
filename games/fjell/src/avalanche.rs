//! Avalanches: a slab breaks above you and slides as a crowd of snow
//! masses, each accelerating down the fall line and slowing where the
//! ground flattens. Ski fast across a loaded slope after a storm and you
//! may cut one; get caught and it drags you; caught when it stops and you
//! are buried.

use crate::player::{GRAVITY, Mode, Player};
use crate::world::Terrain;
use glam::{Vec2, Vec3};
use seed::Rng;
use ::world::terrain::Ground as _;

#[derive(Clone, Copy, Debug)]
pub struct Packet {
    pub pos: Vec3,
    pub vel: Vec3,
    pub moving: bool,
}

pub struct Avalanche {
    pub packets: Vec<Packet>,
    pub age: f32,
}

impl Avalanche {
    pub fn moving(&self) -> bool {
        self.packets.iter().any(|p| p.moving)
    }
}

/// What the avalanches mean for the player this step.
#[derive(Clone, Copy, Debug, Default)]
pub struct Threat {
    /// 0..1: how close and how fast.
    pub danger: f32,
    /// 0..1: how loud it is here.
    pub rumble: f32,
    /// Seconds caught in the flow.
    pub caught: f32,
    /// A slab broke this step.
    pub released: Option<Vec3>,
    pub buried: bool,
}

pub struct Avalanches {
    pub list: Vec<Avalanche>,
    rng: Rng,
    cooldown: f32,
    caught: f32,
}

impl Avalanches {
    pub fn new(seed: u32) -> Avalanches {
        Avalanches {
            list: Vec::new(),
            rng: Rng::stream(u64::from(seed), 0xa7a1, 0),
            cooldown: 20.0,
            caught: 0.0,
        }
    }

    pub fn clear(&mut self) {
        self.list.clear();
        self.caught = 0.0;
        self.cooldown = 20.0;
    }

    /// Breaks a slab whose crown is upslope of `at`.
    pub fn release(&mut self, t: &Terrain, at: Vec3) {
        let n = t.normal(at.x, at.z);
        let down = Vec2::new(n.x, n.z).normalize_or(Vec2::X);
        let across = Vec2::new(-down.y, down.x);
        let up = self.rng.range(25.0, 55.0);
        let width = self.rng.range(70.0, 170.0);
        let crown = Vec2::new(at.x, at.z) - down * up;
        let mut packets = Vec::with_capacity(96);
        let cols = (width / 4.0) as i32;
        for row in 0..3 {
            for col in 0..cols {
                let off =
                    (col as f32 / cols.max(1) as f32 - 0.5) * width + self.rng.bipolar() * 2.0;
                let p = crown + across * off + down * (row as f32 * 5.0 + self.rng.unit() * 3.0);
                packets.push(Packet {
                    pos: Vec3::new(p.x, t.height(p.x, p.y) + 0.5, p.y),
                    vel: Vec3::ZERO,
                    moving: true,
                });
            }
        }
        self.list.push(Avalanche { packets, age: 0.0 });
        self.cooldown = 25.0;
    }

    /// One step: maybe a slab breaks under the player; the flows slide; the
    /// player is caught, dragged, buried.
    pub fn step(&mut self, dt: f32, t: &Terrain, player: &mut Player, fresh_snow: f32) -> Threat {
        let mut threat = Threat::default();
        self.cooldown = (self.cooldown - dt).max(0.0);
        // a loaded slope may break under a skier
        if self.cooldown <= 0.0 && matches!(player.mode, Mode::Ski | Mode::Walk) {
            let s = t.surface(player.pos.x, player.pos.z);
            let ny = s.normal.y;
            if (0.62..0.9).contains(&ny) && s.snow > 0.6 && player.pos.y > 150.0 {
                let speed = player.speed();
                let load = 0.01 + 0.18 * fresh_snow;
                let cut = if player.mode == Mode::Ski {
                    (speed / 15.0).min(1.6)
                } else {
                    0.15
                };
                let steep = 1.0 - (ny - 0.62) / 0.28;
                if self.rng.unit() < load * cut * steep * dt {
                    self.release(t, player.pos);
                    threat.released = Some(player.pos);
                }
            }
        }
        let mut nearest = f32::MAX;
        let mut drag: Option<Vec3> = None;
        for av in &mut self.list {
            av.age += dt;
            for p in &mut av.packets {
                if !p.moving {
                    continue;
                }
                let n = t.normal(p.pos.x, p.pos.z);
                let g = Vec3::new(0.0, -GRAVITY, 0.0);
                let gt = g - n * g.dot(n);
                p.vel -= n * p.vel.dot(n);
                p.vel += gt * dt;
                let sp = p.vel.length();
                let fric = 0.22 * GRAVITY * n.y * dt;
                p.vel = if sp <= fric {
                    Vec3::ZERO
                } else {
                    p.vel * (1.0 - fric / sp)
                };
                p.vel *= 1.0 / (1.0 + 0.0025 * sp * dt);
                p.pos += p.vel * dt;
                p.pos.y = t.height(p.pos.x, p.pos.z) + 0.5;
                if p.vel.length() < 0.6 && av.age > 2.0 {
                    p.moving = false;
                }
                if av.age > 90.0 {
                    p.moving = false;
                }
                let d = p.pos.distance(player.pos);
                let threat_d = d - p.vel.length() * 1.5;
                nearest = nearest.min(threat_d);
                if d < 5.0 && p.vel.length() > 2.0 && !matches!(player.mode, Mode::Climb) {
                    drag = Some(drag.map_or(p.vel, |v| (v + p.vel) * 0.5));
                }
            }
        }
        self.list.retain(|a| a.moving() || a.age < 30.0);
        if let Some(v) = drag {
            self.caught += dt;
            player.vel += (v - player.vel) * (dt * 2.5).min(1.0);
            player.health -= dt * 0.06;
            if !matches!(player.mode, Mode::Tumble(_)) && self.caught > 0.5 {
                player.mode = Mode::Tumble(1.0);
            }
        } else if self.caught > 0.0 {
            // the flow has passed or stopped around you
            let still_moving = self.list.iter().any(Avalanche::moving);
            if self.caught > 2.5 && !still_moving {
                threat.buried = true;
            }
            self.caught = (self.caught - dt * 2.0).max(0.0);
        }
        threat.caught = self.caught;
        if nearest < f32::MAX {
            threat.danger = (1.0 - (nearest - 10.0) / 150.0).clamp(0.0, 1.0);
            threat.rumble = (1.0 - nearest / 400.0).clamp(0.0, 1.0);
        }
        threat
    }
}
