//! The game thread samples collision geometry. The audio thread gets scalar
//! targets, never a reference to the room, prop list or material catalogue.
use super::{Knob, SR, TAU, tail};
use crate::api::{Kind, Mat};
use crate::maps::Map;
use crate::sim::Sim;
use crate::space::Space;
use glam::Vec3;

fn bounce(mat: Mat) -> f32 {
    match mat {
        Mat::Fabric | Mat::Carpet | Mat::Foliage => 0.14,
        Mat::Rubber | Mat::Leather | Mat::Paper => 0.28,
        Mat::Wood | Mat::Plastic | Mat::Plaster => 0.5,
        Mat::Metal | Mat::Glass | Mat::Tile | Mat::Stone => 0.96,
        _ => 0.81,
    }
}

#[derive(Default)]
pub(super) struct Room {
    pub wet: f32,
    pub delay: f32,
    pub hard: f32,
    pub powder: bool,
    pub(super) shelter: f32,
    metal: f32,
    bias: Vec3,
}

impl Room {
    fn sample(space: &Space, eye: Vec3, resort: bool) -> Self {
        let floor = space.ray(eye, Vec3::NEG_Y * 2.5);
        let powder = resort && floor.blocked && floor.mat == Mat::Plaster;
        let mut hard = if !floor.blocked {
            0.0
        } else if powder {
            0.08
        } else {
            bounce(floor.mat)
        };
        let mut count = 1.0;
        let mut length = 0.0;
        let mut bias = Vec3::ZERO;
        let mut shelter = 0.0_f32;
        let mut metal = 0.0_f32;
        // Four ear-height paths, four down toward furniture, then the ceiling
        // and four sloping sky paths. A high warehouse roof still keeps rain out.
        for i in 0..13 {
            let (s, c) = (i as f32 * TAU / 8.0).sin_cos();
            let dir = match i {
                0..8 => Vec3::new(c, if i % 2 == 1 { -0.23 } else { 0.0 }, s),
                8 => Vec3::Y,
                9 => Vec3::Y + Vec3::X,
                10 => Vec3::Y - Vec3::X,
                11 => Vec3::Y + Vec3::Z,
                _ => Vec3::Y - Vec3::Z,
            };
            let dir = dir.normalize();
            let hit = space.ray(eye, dir * 32.0);
            if hit.blocked {
                let d = eye.distance(hit.end).min(32.0);
                let reflect = bounce(hit.mat);
                hard += reflect;
                length += d;
                count += 1.0;
                bias += dir * (reflect / (1.0 + 0.25 * d));
                if hit.mat == Mat::Metal {
                    metal += 0.2;
                }
                shelter += match i {
                    8 => 0.6,
                    9.. => 0.1,
                    _ => 0.0,
                };
            }
        }
        let hard = hard / count;
        let closure = (count - 1.0) / 13.0;
        Self {
            hard,
            wet: closure * hard * (0.38 + 0.62 * shelter),
            delay: (0.008 + 2.0 * length / (count * 343.0)).min(0.14),
            shelter: shelter.min(1.0),
            metal: metal.min(1.0),
            bias: bias.clamp_length_max(1.0),
            powder,
        }
    }

    pub fn exposure(&self) -> f32 {
        1.0 - self.shelter * 0.94
    }

    pub fn pan(&self, right: Vec3) -> f32 {
        self.bias.dot(right).clamp(-1.0, 1.0)
    }
}

#[derive(Default, Copy, Clone)]
struct Motor {
    delta: Vec3,
    gain: f32,
    load: f32,
    id: u32,
}

#[derive(Default)]
pub(super) struct Scene {
    pub room: Room,
    stamp: Option<(Map, u64, bool, u64)>,
    motors: [Motor; 3],
    eye: Vec3,
    pub rays: u8,
    pub kit: f32,
}

impl Scene {
    pub fn update(&mut self, sim: &Sim, moving: bool, eye: Vec3, right: Vec3, send: &Bus) {
        self.rays = 4;
        let resort = sim.map == Map::Resort;
        let w = &sim.w;
        let gear = w.bag.gear();
        self.kit = bounce(gear.mat) * (0.55 + 0.09 * f32::from(gear.fins));
        // Live mechanisms change nearly every tick, so keep the normal probe
        // cadence in play. Paused cameras and edits have no ticking clock.
        let revision = sim.space.revision();
        if self.stamp.is_none_or(|(map, tick, active, geometry)| {
            map != sim.map
                || tick.abs_diff(w.time) >= 8
                || moving != active
                || self.eye.distance_squared(eye) > 16.0
                || (!moving && (geometry != revision || self.eye != eye))
        }) {
            self.stamp = Some((sim.map, w.time, moving, revision));
            self.eye = eye;
            self.room = Room::sample(&sim.space, eye, resort);
            self.motors = [Motor::default(); 3];
            let [lift, rail, plant] = &mut self.motors;
            for (i, p) in w.props.iter().enumerate() {
                if p.broken {
                    continue;
                }
                let (slot, idle) = match (p.kind, p.name.as_str()) {
                    (Kind::Slide(_), "Train door") => (&mut *rail, 0.42),
                    (Kind::Lift(_), "Transfer bogie" | "Rail trolley") => (&mut *rail, 0.18),
                    (Kind::Lift(d), _) if d.y.abs() > 0.1 => (&mut *lift, 0.13),
                    (Kind::Lift(_), _) | (Kind::Slide(_), "Stamping platen") => (&mut *plant, 0.33),
                    (Kind::Slide(_), _) => (&mut *plant, 0.0),
                    _ => continue,
                };
                let center = p.blocks().find(|b| b.solid).map_or(p.pos, |b| b.center);
                let delta = center - eye;
                let d2 = delta.length_squared();
                if d2 > 30.0 * 30.0 {
                    continue;
                }
                let speed = if moving && p.open != f32::from(u8::from(p.active)) {
                    sim.surface_velocity.get(i).map_or(0.0, |v| v.length())
                } else {
                    0.0
                };
                let load = (speed / 2.1).min(1.0);
                let gain = (idle + (1.0 - idle) * load) / (1.0 + d2 * 0.032);
                if gain > slot.gain {
                    *slot = Motor {
                        delta,
                        gain,
                        load,
                        id: p.id,
                    };
                }
            }
            for motor in &mut self.motors {
                if motor.gain > 0.0
                    && sim
                        .space
                        .sweep(eye, motor.delta, Vec3::ZERO, Vec3::ZERO, motor.id)
                        .blocked
                {
                    motor.gain *= 0.21;
                }
            }
        }
        for (m, knobs) in self.motors.iter().zip(&send.motors) {
            let pan = m.delta.normalize_or_zero().dot(right).clamp(-0.95, 0.95);
            let [left, right, load] = knobs;
            left.set(m.gain * (0.5 - pan * 0.5).sqrt());
            right.set(m.gain * (0.5 + pan * 0.5).sqrt());
            load.set(m.load);
        }
        let [ski, slide, _] = w.body.gait;
        let glide = if moving && self.room.powder && w.body.ground {
            (ski + slide).min(1.0) * (w.speed() / 14.0).min(1.0)
        } else {
            0.0
        };
        let exposure = self.room.exposure();
        send.air.set(exposure);
        send.metal.set(self.room.metal);
        send.room.set(self.room.wet);
        send.snow
            .set(if resort { w.rules.rain * exposure } else { 0.0 });
        send.glide.set(glide);
    }
}

#[derive(Clone, Default)]
pub(super) struct Bus {
    motors: [[Knob; 3]; 3],
    room: Knob,
    metal: Knob,
    air: Knob,
    snow: Knob,
    glide: Knob,
    pub crunch: Knob,
    pub kit: Knob,
    pub wash: Knob,
}

#[derive(Default)]
pub(super) struct Bed {
    motors: [[f32; 3]; 3],
    phase: [f32; 3],
    beat: f32,
    crunch: f32,
    kit: f32,
    wash: f32,
    weather: [f32; 5],
}

fn ease(v: &mut f32, target: f32, alpha: f32) {
    let diff = target - *v;
    *v = if diff.abs() < 0.0001 {
        target
    } else {
        *v + diff * alpha
    };
}

impl Bed {
    // Smooth targets at block rate, including newly occluded sources.
    pub fn begin(&mut self, send: &Bus, frames: usize) {
        let alpha = frames as f32 / (frames as f32 + 0.04 * SR);
        for (voice, knobs) in self.motors.iter_mut().zip(&send.motors) {
            for (v, k) in voice.iter_mut().zip(knobs) {
                ease(v, k.get(), alpha);
            }
        }
        for (v, k) in self.weather.iter_mut().zip([
            &send.air,
            &send.room,
            &send.metal,
            &send.snow,
            &send.glide,
        ]) {
            ease(v, k.get(), alpha);
        }
        self.crunch = self.crunch.max(send.crunch.take());
        self.kit = self.kit.max(send.kit.take());
        self.wash = self.wash.max(send.wash.take());
    }

    pub fn hum(&self, phase: f32) -> f32 {
        let [_, room, metal, ..] = self.weather;
        (phase.sin() + (0.16 + 0.75 * metal) * (phase * 3.0).sin()) * room * 0.018
    }

    pub fn tick(&mut self, n: f32, m: f32, low: f32, mid: f32, side: f32, wind: f32) -> (f32, f32) {
        let [air, room, metal, snow, glide] = self.weather;
        let gust = 1.0 + 0.35 * wind.sin();
        let flurry = snow * gust * 0.075;
        self.crunch = tail(self.crunch * 0.9995);
        let edge = (glide * 0.045 + self.crunch * 0.14) * (0.5 + n.abs());
        self.kit = tail(self.kit * 0.998);
        let bed = (n - mid) * self.kit * 0.032
            + low * (air * 0.11 + flurry)
            + (mid - low) * (room * 0.012 + edge);
        // Diffuse decay under the two discrete clip returns. Hard enclosed
        // spaces retain high-frequency energy longer than furnished rooms.
        self.wash = tail(self.wash * (0.9993 + room * 0.00056));
        let diffuse = self.wash * (0.08 + room * 0.12);
        let mut l = bed + diffuse * mid + (n - mid) * flurry * 0.08;
        let mut r = bed + diffuse * side + (m - side) * flurry * 0.08;
        self.beat = (self.beat + TAU / SR * 1.7) % TAU;
        for (i, ([left, right, load], phase)) in
            self.motors.into_iter().zip(&mut self.phase).enumerate()
        {
            if left + right <= 0.0 {
                continue;
            }
            let hz = match i {
                0 => 77.0,
                1 => 44.0,
                _ => 106.0,
            };
            *phase = (*phase + TAU / SR * hz * (1.0 + 0.45 * load)) % TAU;
            let tone = phase.sin();
            let texture = match i {
                0 => (*phase * 4.0).sin() * 0.4 + low,
                1 => (self.beat.sin().powi(8) * 2.6 * load + 0.3) * side + m * 0.18,
                _ => tone.signum() * 0.33 + (n - mid) * 0.32,
            };
            let motor = (tone + texture * (0.5 + load + metal * 0.4)) * 0.065;
            l += motor * left;
            r += motor * right;
        }
        (l, r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{Block, Prop, Room as Geometry};
    use play::Source;

    #[test]
    fn shelter_distance_and_absorption_follow_the_solid_scene() {
        let probe = |mat, roof: f32| {
            let mut geometry = Geometry::default();
            for y in [-2.0, roof] {
                geometry.blocks.push(Block {
                    center: Vec3::Y * y,
                    half: Vec3::new(40.0, 0.1, 40.0),
                    solid: true,
                    mat,
                    ..Block::default()
                });
            }
            Room::sample(&Space::new(&geometry), Vec3::ZERO, true)
        };
        let hard = probe(Mat::Concrete, 3.0);
        let soft = probe(Mat::Carpet, 3.0);
        let outside = probe(Mat::Plaster, 50.0);
        assert!(hard.wet > soft.wet);
        assert!(hard.delay < probe(Mat::Concrete, 10.0).delay);
        assert!(outside.exposure() > hard.exposure());
        assert!(outside.powder && !hard.powder);
    }

    #[test]
    fn paused_probes_follow_edits_and_short_moves_across_cover() {
        let mut sim = crate::tests::arena();
        let mut scene = Scene::default();
        let bus = Bus::default();
        let eye = sim.eye();
        scene.update(&sim, false, eye, Vec3::X, &bus);
        let outside = scene.room.exposure();
        sim.w.props.push(Prop {
            id: 1,
            pos: eye + Vec3::Y,
            kind: Kind::Fixed,
            parts: vec![Block {
                half: Vec3::new(0.25, 0.05, 0.25),
                solid: true,
                ..Block::default()
            }],
            ..Prop::default()
        });
        sim.space.sync(&sim.w.props);
        scene.update(&sim, false, eye, Vec3::X, &bus);
        let covered = scene.room.exposure();
        assert!(covered < outside);
        let next = eye + Vec3::X * 0.5;
        scene.update(&sim, false, next, Vec3::X, &bus);
        assert!(scene.room.exposure() > covered);
        sim.w.props[0].pos.x += 0.5;
        sim.space.update(&sim.w.props[0]);
        scene.update(&sim, false, next, Vec3::X, &bus);
        assert!(scene.room.exposure() < outside);
    }

    #[test]
    fn live_motors_pan_with_the_listener_and_release_without_allocations() {
        let mut sim = crate::tests::arena();
        let eye = sim.eye();
        sim.w.props.push(Prop {
            id: 1,
            pos: eye + Vec3::X * 4.0,
            kind: Kind::Lift(Vec3::Y),
            active: true,
            ..Prop::default()
        });
        sim.surface_velocity.push(Vec3::Y);
        let mut scene = Scene::default();
        let mut air = super::super::Air::default();
        let bus = &air.mix.bus;
        let [lift, _, _] = &bus.motors;
        let [left, right, load] = lift;
        scene.update(&sim, true, eye, Vec3::X, bus);
        assert!(right.get() > left.get() && load.get() > 0.0);
        scene.update(&sim, true, eye, -Vec3::X, bus);
        assert!(left.get() > right.get());
        bus.crunch.raise(0.8);
        bus.wash.raise(1.0);
        let mut samples = [0.0; 2048];
        assert_no_alloc::assert_no_alloc(|| air.add(&mut samples));
        assert!(samples.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
        sim.w.props.clear();
        sim.w.time += 10;
        scene.update(&sim, true, eye, Vec3::X, &air.mix.bus);
        assert!(scene.motors.iter().all(|m| m.gain == 0.0));
    }
}
