//! Relay: paint a network of roaming signal carriers. Bots telegraph slow,
//! dodgeable motes. Completing a circuit immediately starts another streak.
pub(crate) mod rig;

use crate::api::{Bot, Fx, FxKind, Gear, Kind};
use crate::audio::Cue;
use crate::content::{Chord, Effect};
use crate::settings::Mode;
use crate::sim::{DT, Orb, Sim};
use crate::space::Space;
use glam::{Vec3, vec3};
use surf::body::{basis, units};

const BOT_GRAVITY: f32 = 16.0;
const CHEST: Vec3 = vec3(0.0, 1.03, 0.0);
const LO: Vec3 = vec3(-0.25, 0.0, -0.25);
const HI: Vec3 = vec3(0.25, 1.65, 0.25);

pub fn rhythm(g: Gear, chord: &Chord) -> u16 {
    (chord.rhythm as f32 * (1.13 - 0.055 * g.core as f32))
        .round()
        .max(3.0) as u16
}
pub fn power(g: Gear, chord: &Chord) -> f32 {
    chord.force * (1.12 - g.core as f32 * 0.046)
}

fn sphere(a: Vec3, dir: Vec3, center: Vec3, radius: f32) -> Option<f32> {
    let diff = center - a;
    let along = diff.dot(dir);
    let margin = radius * radius - (diff.length_squared() - along * along);
    if margin < 0.0 || along < -radius {
        None
    } else {
        Some((along - margin.sqrt()).max(0.0))
    }
}

fn stride(space: &Space, b: &mut Bot, wish: Vec3) {
    let mut v = b.vel.lerp(wish, 0.088);
    v.y = (b.vel.y - BOT_GRAVITY * DT).max(-20.0);
    let vertical = space.sweep(b.feet, Vec3::Y * v.y * DT, LO, HI, 0);
    let p = vertical.end;
    if vertical.blocked {
        v.y = 0.0;
    }
    let d = vec3(v.x, 0.0, v.z) * DT;
    let motion = space.sweep(p, d, LO, HI, 0);
    let mut end = motion.end;
    if motion.blocked {
        let up = space.sweep(p, Vec3::Y * 0.33, LO, HI, 0);
        let step = space.sweep(up.end, d, LO, HI, 0);
        if !step.blocked && vertical.blocked {
            end = space.sweep(step.end, Vec3::NEG_Y * 0.34, LO, HI, 0).end;
        } else {
            let slide = d - motion.normal * d.dot(motion.normal);
            end = space.sweep(p, slide, LO, HI, 0).end;
            v -= motion.normal * v.dot(motion.normal);
        }
    }
    b.phase = (b.phase + (end - p).length() * 4.2 + 0.007) % std::f32::consts::TAU;
    b.vel = v;
    b.feet = end;
}

impl Sim {
    // Prefer authored patrol points, but keep at least one carrier in the
    // action when a long run takes the player away from all of them.
    fn arrival(&self, i: usize) -> Option<Vec3> {
        let eye = self.eye();
        let yaw = self.w.body.yaw;
        for angle in [0.0, 0.41, -0.41, 0.78, -0.78, 1.34, -1.34] {
            let dir = basis(yaw + angle * if i.is_multiple_of(2) { 1.0 } else { -1.0 }).0;
            for radius in [6.0, 4.4, 3.0] {
                let high = eye + dir * radius;
                if self.space.ray(eye, high - eye).blocked {
                    continue;
                }
                let ground = self.space.ray(high, Vec3::NEG_Y * 3.6);
                let feet = ground.end + Vec3::Y * 0.006;
                if ground.normal.y < 0.72
                    || !self.space.clear(feet, HI.y)
                    || self.space.ray(eye, feet + CHEST - eye).blocked
                    || self
                        .w
                        .bots
                        .iter()
                        .any(|b| b.hp > 0.0 && b.feet.distance_squared(feet) < 1.69)
                {
                    continue;
                }
                return Some(feet);
            }
        }
        None
    }
    fn bot(&self, i: usize) -> Option<Bot> {
        let a = self.room.yaw + (i as f32 * 2.41).sin();
        let p = self
            .room
            .bots
            .get(i % self.room.bots.len().max(1))
            .copied()
            .unwrap_or(self.room.spawn + basis(a).0 * (3.0 + i as f32 * 0.5));
        let mut feet = self.space.spawn(p, HI.y).or_else(|| self.arrival(i))?;
        let offset = feet + CHEST - self.eye();
        let busy = self
            .w
            .bots
            .iter()
            .any(|b| b.hp > 0.0 && b.feet.distance_squared(feet) < 1.2);
        let quiet = self.w.bots.iter().all(|b| {
            b.hp == 0.0
                || self
                    .space
                    .ray(self.eye(), b.feet + CHEST - self.eye())
                    .blocked
        });
        if (busy
            || (quiet
                && (offset.length() > 15.0
                    || offset.normalize_or_zero().dot(self.aim()) < 0.68
                    || self.space.ray(self.eye(), offset).blocked)))
            && let Some(candidate) = self.arrival(i)
        {
            feet = candidate;
        }
        let delta = self.w.body.feet - feet;
        Some(Bot {
            feet,
            yaw: delta.x.atan2(-delta.z),
            hp: 1.0,
            phase: i as f32,
            color: match i % 4 {
                0 => 0xff643e,
                1 => 0xffbd40,
                2 => 0xee509d,
                _ => 0xbc7cff,
            },
            ..Bot::default()
        })
    }
    pub fn population(&mut self) {
        let count = self.w.rules.count();
        self.w.bots.truncate(count);
        for i in self.w.bots.len()..count {
            if let Some(bot) = self.bot(i) {
                self.w.bots.push(bot);
            }
        }
        if count == 0 {
            self.w.orbs.clear();
        }
    }
    fn beam(&mut self, a: Vec3, b: Vec3, color: u32, size: f32) {
        self.emit(
            Fx {
                kind: FxKind::Beam,
                a,
                b,
                color,
                size,
                life: 1.0,
            },
            Vec3::ZERO,
            0.104,
        );
    }
    pub fn shower(&mut self, a: Vec3, color: u32, count: usize) {
        for i in 0..count {
            let angle = self.w.time as f32 * 0.71 + 2.399 * i as f32;
            let speed =
                basis(angle).0 * (1.0 + (angle * 5.3).cos()) + Vec3::Y * (1.7 + angle.sin() * 1.68);
            self.emit(
                Fx {
                    kind: FxKind::Spark,
                    a,
                    color,
                    life: 1.0,
                    size: 0.025,
                    ..Fx::default()
                },
                speed,
                0.34,
            );
        }
    }
    fn tag(&mut self, i: usize, amount: f32, effect: Effect, color: u32) -> bool {
        let Some(b) = self.w.bots.get_mut(i) else {
            return false;
        };
        if b.hp <= 0.0 {
            return false;
        }
        b.hp = (b.hp - amount).max(0.0);
        b.flash = 1.0;
        let p = b.feet + CHEST;
        let reset = b.hp == 0.0;
        if reset {
            b.down = 0.0;
            b.rig = None;
        }
        if matches!(effect, Effect::Slow) {
            b.charge *= 0.3;
            b.vel *= 0.12;
        }
        if matches!(effect, Effect::Mend) {
            self.w.sync = (self.w.sync + 0.095).min(1.0);
        }
        self.linked = 1.0;
        if !reset {
            self.sound(Cue::Link, p, 0.52, 1.0);
            return false;
        }
        self.w.resets = self.w.resets.saturating_add(1);
        self.w.chain = (self.w.chain + 1).min(99);
        self.w.combo = 390;
        let bonus = if self.mover.surf.is_some() {
            3
        } else if !self.w.body.ground {
            2
        } else {
            1
        };
        self.w.points = self.w.points.saturating_add(100 * self.w.chain * bonus);
        self.w.dash = 0;
        self.w.sync = (self.w.sync + 0.08).min(1.0);
        self.shower(p, color, 18);
        self.flash(FxKind::Ring, p, color, 0.26, 0.46);
        self.sound(Cue::Reset, p, 0.83, 0.9 + self.w.chain.min(9) as f32 * 0.07);
        if self.w.rules.mode == Mode::Relay && self.w.resets.is_multiple_of(self.w.rules.goal) {
            self.say(format!(
                "CIRCUIT {}   /   {} pts",
                self.w.resets / self.w.rules.goal,
                self.w.points
            ));
            self.sound(Cue::Bell, self.eye(), 1.0, 1.0);
            self.w.rules.tempo = (self.w.rules.tempo + 0.1).min(3.0);
            self.w.sync = 1.0;
        }
        true
    }
    pub fn pulse(&mut self) {
        let g = self.w.bag.gear();
        let Some(c) = self.lib.chord(g) else { return };
        self.w.cooldown = rhythm(g, c);
        let strength = power(g, c) * if self.w.prism > 0 { 2.0 } else { 1.0 };
        let (effect, tone) = (c.effect, c.tone);
        let a = self.eye();
        let dir = self.aim();
        let hit = self.space.ray(a, dir * 90.0);
        let mut length = hit.end.distance(a);
        let mut first = None;
        for (i, b) in self.w.bots.iter().enumerate() {
            if b.hp <= 0.0 {
                continue;
            }
            for y in [0.41, 0.78, 1.13, 1.45] {
                let center = b.feet + Vec3::Y * y;
                if let Some(t) = sphere(a, dir, center, 0.405 + g.fins as f32 * 0.014)
                    && t < length
                {
                    length = t;
                    first = Some(i);
                }
            }
        }
        let p = a + dir * length;
        let right = basis(self.w.body.yaw + self.head).1;
        let offset = (right * 0.18 + dir.cross(right) * 0.16) * (1.0 - self.w.body.focus * 0.64);
        self.beam(a + dir * 0.44 + offset, p, g.glow, 0.018 + strength * 0.012);
        self.w.body.kick = 1.0;
        self.w.bag.scuff();
        self.sound(Cue::Pulse, a, 0.74, tone);
        self.w
            .orbs
            .retain(|o| !sphere(a, dir, o.p, 0.32).is_some_and(|d| d < length));
        if first.is_some() || hit.blocked {
            self.shower(p, g.glow, 5);
            self.flash(FxKind::Ring, p, g.glow, 0.09, 0.12);
        }
        let reset = first.is_some_and(|i| self.tag(i, strength, effect, g.glow));
        if first.is_none()
            && hit.id != 0
            && let Some(prop) = self.w.props.iter_mut().find(|x| x.id == hit.id)
        {
            if matches!(prop.kind, Kind::Loose) {
                prop.vel += dir * (5.0 / prop.mass.max(0.8).sqrt());
            }
            if matches!(prop.kind, Kind::Breakable) {
                prop.broken = true;
                self.space.update(prop);
                self.sound(Cue::Glass, p, 0.8, 1.0);
                self.shower(p, 0xcdeaff, 14);
            }
        }
        if matches!(effect, Effect::Lift) && length < 3.0 && dir.y < -0.35 {
            self.mover.vel += units(-dir * 6.5);
        }
        let range = match effect {
            Effect::Chain if first.is_some() => 5.5,
            Effect::Bloom => 3.6,
            Effect::Echo if reset => 6.0,
            _ => return,
        };
        self.flash(FxKind::Ring, p, g.glow, 0.4, 0.54);
        for i in 0..self.w.bots.len() {
            let Some(b) = self.w.bots.get(i) else {
                continue;
            };
            let q = b.feet + CHEST;
            if b.hp == 0.0
                || Some(i) == first
                || p.distance(q) > range
                || self.space.ray(p, q - p).blocked
            {
                continue;
            }
            self.beam(p, q, g.glow, 0.014);
            self.tag(i, strength * 0.62, effect, g.glow);
        }
    }
    pub fn opponents(&mut self) {
        let target = self.w.body.feet + Vec3::Y * self.w.body.height * 0.62;
        let tempo = self.w.rules.tempo;
        for i in 0..self.w.bots.len() {
            let Some(mut b) = self.w.bots.get(i).copied() else {
                continue;
            };
            b.flash *= 0.88;
            if b.hp <= 0.0 || b.feet.y < -65.0 {
                // Prop motion has already updated Space for this tick. The
                // wreck sees exactly that pose, even on ticks without a draw.
                if b.hp <= 0.0 {
                    b.collapse(i, self.w.time as f32 * DT, &self.space);
                }
                b.down += DT;
                if b.down > 2.7 / tempo || b.feet.y < -65.0 {
                    let index = i + self.w.resets as usize % self.room.bots.len().max(1);
                    if let Some(respawn) = self.bot(index) {
                        b = respawn;
                        self.flash(FxKind::Ring, b.feet, b.color, 0.45, 0.35);
                    } else {
                        b.hp = 0.0;
                        b.down = 0.0;
                    }
                }
            } else {
                let pos = b.feet + CHEST;
                let offset = target - pos;
                let dist = offset.length();
                let visible = dist < 32.0 && !self.space.ray(pos, offset).blocked;
                let phase = self.w.time as f32 * 0.019 + i as f32 * 2.4;
                let mut wish = if visible {
                    b.yaw = offset.x.atan2(-offset.z);
                    let (f, r) = basis(b.yaw);
                    let (space, strafe) = match i % 3 {
                        0 => (5.6, 1.72),
                        1 => (3.2, 1.15),
                        _ => (8.0, 2.35),
                    };
                    f * (dist - space).clamp(-1.4, 2.5) + r * phase.sin() * strafe
                } else {
                    let n = (self.w.time as usize / 410 + i + 1) % self.room.bots.len().max(1);
                    let waypoint = self.room.bots.get(n).copied().unwrap_or(target);
                    let d = waypoint - b.feet;
                    b.yaw = d.x.atan2(-d.z) + 0.8 * phase.sin();
                    basis(b.yaw).0 * 1.8
                };
                for (j, other) in self.w.bots.iter().enumerate() {
                    if i == j || other.hp == 0.0 {
                        continue;
                    }
                    let d = b.feet - other.feet;
                    if d.length_squared() < 1.7 {
                        wish += d.normalize_or_zero() * 2.5;
                    }
                }
                if dist < 1.6 {
                    wish -= offset.normalize_or_zero() * 3.0;
                }
                stride(&self.space, &mut b, wish * tempo.sqrt());
                if visible {
                    b.charge += DT * tempo / (1.75 + (i % 4) as f32 * 0.24);
                    if b.charge >= 1.0 {
                        b.charge = 0.0;
                        let v = offset.normalize_or_zero() * (6.5 + tempo * 1.8);
                        if self.w.orbs.len() < 80 {
                            self.w.orbs.push(Orb {
                                p: pos,
                                v,
                                life: 4.0,
                                color: b.color,
                            });
                        }
                        self.sound(Cue::Bot, pos, 0.65, 0.9 + (i % 4) as f32 * 0.1);
                    }
                } else {
                    b.charge = (b.charge - DT * 0.22).max(0.0);
                    if self.w.time % 850 == (i as u64 * 131 + 500) % 850
                        && self.w.bots.iter().all(|other| {
                            other.hp <= 0.0
                                || (other.feet + CHEST).distance(target) > 22.0
                                || self.space.ray(target, other.feet + CHEST - target).blocked
                        })
                        && let Some(feet) = self.arrival(i)
                    {
                        b.feet = feet;
                        b.vel = Vec3::ZERO;
                        b.charge = 0.0;
                        self.flash(FxKind::Ring, feet, b.color, 0.45, 0.35);
                        self.sound(Cue::Bell, feet, 0.42, 0.72);
                    }
                }
            }
            if let Some(dst) = self.w.bots.get_mut(i) {
                *dst = b;
            }
        }
        let mut drained = false;
        let height = self.w.body.height;
        let feet = self.w.body.feet;
        self.w.orbs.retain_mut(|orb| {
            orb.life -= DT;
            let d = orb.v * DT;
            if orb.life <= 0.0 || self.space.ray(orb.p, d).blocked {
                return false;
            }
            orb.p += d;
            let near = feet + Vec3::Y * (orb.p.y - feet.y).clamp(0.0, height);
            if near.distance(orb.p) > 0.405 {
                return true;
            }
            drained = true;
            false
        });
        if drained && self.w.hurt < 120 {
            self.w.hurt = 150;
            self.w.sync = (self.w.sync - 0.18).max(0.0);
            self.sound(Cue::Drain, self.eye(), 0.95, 1.0);
            if self.w.sync == 0.0 {
                self.w.chain = 0;
                self.w.combo = 0;
                self.running = false;
                if self.home() {
                    self.say("SYNC LOST   /   Reconnected");
                } else {
                    self.w.sync = 1.0;
                }
                self.w.hurt = 240;
            }
        }
    }
}
