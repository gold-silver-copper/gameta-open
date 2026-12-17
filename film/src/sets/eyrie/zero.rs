//! STUNDE NULL: two shots of Germany's air war from the German side, the
//! cost in plain sight. Over the Channel in August 1940 from inside a
//! Heinkel formation, and Hamburg burning under the bombers in July 1943.

use crate::sets::eyrie::air::{self, Kind, Sun, pose};
use crate::sets::eyrie::shots::{Script, clouds, ease, glow, hash, heap, lerp, lin, look, sprite, tracer};
use eyrie::gfx::{Lighting, Shot};
use glam::{Vec3 as V3, vec3 as v3};
use seed::Rng;

/// Smooth hand-held wander, -1..1 roughly, a few incommensurate sines.
fn wander(t: f32, k: f32) -> f32 {
    (t * 0.61 + k).sin() * 0.5 + (t * 1.37 + k * 2.3).sin() * 0.3 + (t * 2.9 + k * 4.1).sin() * 0.2
}

/// Smoke and fire streaming from `path`'s engine `engine` since `from`.
fn burning(shot: &mut Shot, path: &dyn Fn(f32) -> V3, engine: V3, from: f32, t: f32, drift: V3, dark: f32) {
    for k in 0..300u32 {
        let tk = from + k as f32 * 0.025;
        let age = t - tk;
        if age < 0.0 {
            break;
        }
        let p = pose(path, tk);
        let wobble = v3(hash(k) - 0.5, hash(k + 5) - 0.5, hash(k + 9) - 0.5) * (1.5 + age * 2.5);
        let at = p.at(engine) + drift * age + wobble;
        let fade = (1.0 - age / 7.5).max(0.0);
        if age < 0.12 {
            let f = 1.0 - age / 0.12;
            sprite(shot, at, 1.0 + age * 4.0, [5.0 * f + 0.3, 1.8 * f + 0.1, 0.4 * f], 0.8);
        } else {
            sprite(shot, at, 2.6 + age * 6.0, [dark, dark * 0.92, dark * 0.86], 0.6 * fade * fade);
        }
    }
    let p = pose(path, t);
    let flick = 0.8 + 0.2 * (t * 41.0).sin();
    sprite(shot, p.at(engine), 2.2 * flick, [14.0, 5.5, 1.2], 1.0);
}

// ---------------------------------------------------------------------------
// The Channel, August 1940.

pub struct Channel {
    heinkel: Kind,
    spit: Kind,
    heaps: Vec<Vec<[f32; 4]>>,
    sun: Sun,
    light: Lighting,
}

const CH_ALT: f32 = 620.0;
const CH_SPEED: f32 = 92.0;
const CH_Z0: f32 = 5300.0;

/// The formation around ours (index 0): right (-x is the pilot's right,
/// flying -z), up, back.
const WING: [(f32, f32, f32); 13] = [
    (0.0, 0.0, 0.0),
    (24.0, -4.0, -40.0),
    (-30.0, 2.0, -30.0),
    (2.0, 7.0, -62.0),
    (-60.0, 4.0, -78.0),
    (62.0, 9.0, -96.0),
    (-8.0, 15.0, -150.0),
    (-40.0, 12.0, -170.0),
    (30.0, 18.0, -178.0),
    (-110.0, -10.0, -120.0),
    (105.0, -14.0, -60.0),
    (-150.0, -8.0, -170.0),
    (150.0, -12.0, -140.0),
];
/// The Heinkel beside us that is hit, and when it is hit.
const CH_HIT: usize = 1;
const CH_HIT_T: f32 = 7.15;

fn ch_base(t: f32) -> V3 {
    v3(0.0, CH_ALT, CH_Z0 - CH_SPEED * t)
}

fn ch_ship(i: usize, t: f32) -> V3 {
    let w = WING.get(i).copied().unwrap_or((0.0, 0.0, 0.0));
    let f = i as f32 * 1.7;
    // Rising and falling gently, each on its own swell (ours, the one we
    // follow, keeps closest station).
    let a = if i == 0 { 0.4 } else { 1.0 };
    let mut p = ch_base(t) + v3(w.0 + (t * 0.31 + f).sin() * 1.6, w.1 + (t * 0.47 + f * 1.3).sin() * 2.2 * a + (t * 1.1 + f).sin() * 0.4, w.2 + (t * 0.23 + f).sin() * 2.0);
    if i == CH_HIT {
        let s = (t - CH_HIT_T).max(0.0);
        // Its left engine gone, it slides off to the right and down, and
        // falls back out of the formation.
        p = p + v3(s * 3.0 - s * s * 0.5, -s * s * 2.4 - s * 2.0, s * s * 1.1);
    }
    p
}

/// The Spitfires: where each passes through the formation, and when.
const CH_SPITS: [(f32, f32, f32); 4] = [(-22.0, 9.0, 6.6), (14.0, 22.0, 6.75), (-70.0, 30.0, 6.95), (45.0, 4.0, 7.15)];

/// Head-on from ahead and above, diving through the formation, closing at
/// some 250 m/s.
fn ch_spit(s: usize, t: f32) -> V3 {
    let (x0, y0, tp) = CH_SPITS.get(s).copied().unwrap_or((0.0, 0.0, 0.0));
    let u = t - tp;
    let rel = v3(x0 + 1.5 * u * u * if s % 2 == 0 { 1.0 } else { -1.0 }, y0 - 55.0 * u - 6.0 * u * u, -60.0 + 250.0 * u);
    ch_base(t) + rel
}

fn ch_sun() -> V3 {
    v3(-0.5, 0.52, 0.69).normalize_or_zero()
}

impl Channel {
    pub fn new() -> Channel {
        let mut rng = Rng::new(19400813);
        let base = 1950.0;
        let mut heaps = Vec::new();
        while heaps.len() < 60 {
            let (x, z) = (rng.range(-9000.0, 9000.0), rng.range(-12000.0, 9000.0));
            // Fair-weather cumulus over the land; a few strays over the sea.
            let land = z < 600.0;
            if !land && (rng.chance(0.8) || x.abs() < 2500.0) {
                continue;
            }
            if land && z > -1500.0 && x.abs() < 900.0 {
                continue;
            }
            let w = rng.range(300.0, 750.0);
            let h = w * rng.range(0.6, 2.0);
            heaps.push(heap(&mut rng, x, z, base, w, h));
        }
        let s = ch_sun();
        let sun_col = [1.9, 1.78, 1.56];
        let light = Lighting {
            sun: [s.x, s.y, s.z],
            day: 1.0,
            sun_col,
            ambient: [0.32, 0.38, 0.46],
            haze: lin(0xBFC8CE),
            zenith: lin(0x3A64A6),
            horizon: lin(0xCAD4DC),
            sea_deep: lin(0x1A3A4C),
            sea_shallow: lin(0x4A7E80),
            rock: lin(0xF2EEE2),
            sand: lin(0xD8CCAE),
            snow: 0.0,
        };
        Channel {
            heinkel: air::heinkel(),
            spit: air::spitfire(),
            heaps,
            sun: Sun { dir: s, col: sun_col, sky: [0.38, 0.45, 0.56], ground: [0.2, 0.24, 0.26] },
            light,
        }
    }
}

impl Script for Channel {
    fn world(&self) -> (u64, usize, V3) {
        (19400813, 1, ch_sun())
    }

    fn downs(&self) -> bool {
        true
    }

    fn frame(&self, shot: &mut Shot, t: f32, _length: f32) {
        shot.light = self.light;
        shot.cloud_base = 1950.0;
        shot.wind = [2.0, -3.0];
        shot.season = 1;
        shot.vignette = 0.4;
        clouds(shot, &self.heaps);

        // The camera rides behind and above ours, in the next aircraft back,
        // drifting and bobbing as if held by hand.
        let ours = pose(&|t| ch_ship(0, t), t);
        let shake = v3(wander(t, 0.0) * 0.5, wander(t, 3.0) * 0.45 + (t * 7.3).sin() * 0.04, wander(t, 6.0) * 0.4);
        let drift = ease(0.0, 14.0, t);
        let pos = ch_base(t) + v3(5.0 - 2.0 * drift, 6.0, 33.0) + shake;
        let ahead = ch_base(t) + v3(-8.0 + 8.0 * drift + wander(t * 0.8, 9.0) * 3.0, -38.0 + wander(t * 0.7, 12.0) * 3.0, -600.0);
        let up = v3(wander(t * 0.6, 15.0) * 0.025 + 0.02, 1.0, 0.0).normalize_or_zero();
        // The eye is drawn to the stricken Heinkel and follows it down a
        // while, then back to the coast.
        let follow = ease(CH_HIT_T + 0.2, CH_HIT_T + 1.8, t) * (1.0 - ease(CH_HIT_T + 3.6, CH_HIT_T + 5.6, t)) * 0.4;
        let dir = lerp((ahead - pos).normalize_or_zero(), (ch_ship(CH_HIT, t) - pos).normalize_or_zero(), follow).normalize_or_zero();
        let cam = look(pos, pos + dir * 100.0, up, 46.0);
        let eye = cam.pos;
        shot.cam = Some(cam);
        shot.focus = [ours.pos.x, ours.pos.y, ours.pos.z];

        for i in 0..WING.len() {
            let p = pose(&|t| ch_ship(i, t), t);
            air::draw(shot, &self.heinkel, &p, &self.sun, eye, t, 1.0 + i as f32 * 0.013);
        }
        for s in 0..CH_SPITS.len() {
            let f = |t: f32| ch_spit(s, t);
            let p = pose(&f, t);
            if (p.pos - eye).length() < 4000.0 {
                air::draw(shot, &self.spit, &p, &self.sun, eye, t, 1.1);
            }
            let tp = CH_SPITS.get(s).map(|c| c.2).unwrap_or(0.0);
            let target = |t: f32| ch_ship(CH_HIT, t + 0.25);
            let aim: Option<&dyn Fn(f32) -> V3> = if s == 0 { Some(&target) } else { None };
            tracer(shot, &f, &self.spit.guns, tp - 2.1, tp - 0.55, t, 740.0, aim, 31 + s as u32 * 57);
        }
        // Our gunners fire back as the fighters flash past.
        for (n, (b, s)) in [(0usize, 0usize), (2, 1), (3, 2), (4, 3), (0, 1)].into_iter().enumerate() {
            let bp = |t: f32| ch_ship(b, t);
            let target = move |t: f32| ch_spit(s, t + 0.15);
            let tp = CH_SPITS.get(s).map(|c| c.2).unwrap_or(0.0);
            let from = if n == 4 { tp - 1.2 } else { tp + 0.15 };
            let to = if n == 4 { tp - 0.3 } else { tp + 1.3 };
            tracer(shot, &bp, &self.heinkel.guns, from, to, t, 600.0, Some(&target), 700 + n as u32 * 19);
        }
        // Strikes sparkling along the hit Heinkel's wing, then fire.
        let hb = |t: f32| ch_ship(CH_HIT, t);
        let hp = pose(&hb, t);
        for k in 0..50u32 {
            let tk = CH_HIT_T - 0.9 + k as f32 * 0.02;
            let age = t - tk;
            if (0.0..0.07).contains(&age) {
                let l = v3((hash(k) - 0.3) * 12.0, (hash(k + 99) - 0.5) * 1.2, (hash(k + 7) - 0.5) * 8.0);
                sprite(shot, hp.at(l), 1.2, [40.0, 30.0, 14.0], 1.0);
            }
        }
        if t > CH_HIT_T - 0.2 {
            burning(shot, &hb, v3(-3.9, 0.2, 1.4), CH_HIT_T - 0.2, t, v3(2.0, 1.0, 3.0), 0.03);
            // A thinner trail of glycol from the other engine.
            if t > CH_HIT_T + 0.8 {
                for k in 0..160u32 {
                    let tk = CH_HIT_T + 0.8 + k as f32 * 0.04;
                    let age = t - tk;
                    if age < 0.0 {
                        break;
                    }
                    let p = pose(&hb, tk);
                    sprite(shot, p.at(v3(3.9, 0.0, -0.5)) + v3(0.0, 0.6, 2.0) * age, 1.5 + age * 4.0, [0.8, 0.82, 0.85], 0.12 * (1.0 - age / 6.4).max(0.0));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Gomorrah: Hamburg, July 1943.

pub struct Gomorrah {
    bomber: Kind,
    heaps: Vec<Vec<[f32; 4]>>,
    bursts: Vec<(f32, V3)>,
    lights: Vec<(V3, f32, f32, f32)>,
    sun: Sun,
    light: Lighting,
}

const GO_ALT: f32 = 4200.0;
const GO_SPEED: f32 = 95.0;
const GO_N: usize = 60;
/// The bomber caught in the searchlights.
const CONED: usize = 9;

fn go_ship(i: usize, t: f32) -> V3 {
    let f = i as f32;
    // A loose stream, not a formation: each its own height and track.
    let x = -2300.0 + (hash(i as u32 * 7 + 1) * 3600.0) + GO_SPEED * t;
    let z = 900.0 + (hash(i as u32 * 7 + 2) - 0.5) * 1300.0 + (t * 0.2 + f).sin() * 4.0;
    let y = GO_ALT + (hash(i as u32 * 7 + 3) - 0.5) * 700.0 + (t * 0.3 + f).sin() * 3.0;
    v3(x, y, z)
}

/// Where the fire's light comes from: below.
fn go_fire() -> V3 {
    v3(0.15, -0.95, -0.25).normalize_or_zero()
}

/// Light that the sprite shader would otherwise tint: divides it out so
/// `c` shows as given.
fn emit(light: &Lighting, c: [f32; 3]) -> [f32; 3] {
    let k = |i: usize| {
        let s = light.sun_col.get(i).copied().unwrap_or(1.0) * light.sun[1].max(0.2);
        let a = light.ambient.get(i).copied().unwrap_or(0.0) * 1.5;
        c.get(i).copied().unwrap_or(0.0) / (s + a).max(1e-3)
    };
    [k(0), k(1), k(2)]
}

impl Gomorrah {
    pub fn new() -> Gomorrah {
        let mut rng = Rng::new(19430727);
        // The smoke over the city: towering, lit from beneath.
        let mut heaps = Vec::new();
        for k in 0..16 {
            // Half of them out ahead, under and beyond the stream.
            let a = if k % 3 != 0 { rng.range(0.9, 2.25) } else { rng.range(0.0, std::f32::consts::TAU) };
            let r = rng.range(7000.0, 11000.0);
            let w = rng.range(700.0, 1300.0);
            let h = w * rng.range(1.6, 3.0);
            heaps.push(heap(&mut rng, a.cos() * r, -2500.0 + a.sin() * r, 1400.0, w, h));
        }
        let mut bursts = Vec::new();
        for _ in 0..260 {
            let tb = rng.range(-6.0, 14.0);
            let p = v3(rng.range(-1500.0, 2200.0) + GO_SPEED * tb, GO_ALT + rng.range(-450.0, 400.0), 900.0 + rng.range(-800.0, 800.0));
            bursts.push((tb, p));
        }
        // Searchlights: where each stands, its bearing, its tilt and sweep.
        let mut lights = Vec::new();
        for k in 0..11 {
            let a = k as f32 * 2.4 + rng.range(-0.4, 0.4);
            let r = rng.range(2800.0, 6500.0);
            let p = v3(a.cos() * r * 0.8, 0.0, 1500.0 + a.sin() * r * 0.7);
            lights.push((p, rng.range(0.0, std::f32::consts::TAU), rng.range(0.15, 0.35), rng.range(0.03, 0.09)));
        }
        let s = go_fire();
        let sun_col = [3.6, 1.35, 0.42];
        let light = Lighting {
            sun: [s.x, s.y, s.z],
            day: 0.0,
            sun_col,
            ambient: [0.02, 0.018, 0.025],
            haze: lin(0x4A2010),
            zenith: lin(0x0A0A12),
            horizon: lin(0x8A3A16),
            sea_deep: lin(0x02040A),
            sea_shallow: lin(0x0A0E12),
            rock: lin(0x302820),
            sand: lin(0x302820),
            snow: 0.0,
        };
        Gomorrah {
            bomber: air::heavy(air::NIGHT),
            heaps,
            bursts,
            lights,
            sun: Sun { dir: s, col: [9.0, 3.4, 0.9], sky: [0.02, 0.02, 0.035], ground: [1.2, 0.42, 0.12] },
            light,
        }
    }
}

impl Script for Gomorrah {
    fn world(&self) -> (u64, usize, V3) {
        (19430727, 1, v3(0.3, 0.6, 0.3).normalize_or_zero())
    }

    fn frame(&self, shot: &mut Shot, t: f32, _length: f32) {
        shot.light = self.light;
        shot.cloud_base = 1400.0;
        shot.wind = [3.0, 1.0];
        shot.season = 1;
        shot.vignette = 0.5;
        clouds(shot, &self.heaps);

        // From the burning city, far below, craning up at them.
        let k = ease(0.0, 14.0, t);
        let pos = v3(-400.0 + 40.0 * t, 600.0, -2500.0) + v3(wander(t, 1.0) * 1.5, wander(t, 4.0) * 1.0, 0.0);
        let at = lerp(v3(-700.0, 2700.0, 900.0), v3(900.0, 2850.0, 900.0), k);
        let cam = look(pos, at, v3(0.0, 1.0, 0.0), 46.0);
        let eye = cam.pos;
        shot.cam = Some(cam);
        shot.focus = [at.x, 0.0, at.z];
        shot.exposure = 1.0;

        let coned = go_ship(CONED, t);
        for i in 0..GO_N {
            let p = pose(&|t| go_ship(i, t), t);
            air::draw(shot, &self.bomber, &p, &self.sun, eye, t, 0.9 + hash(i as u32) * 0.2);
        }
        // The searchlights: blue-white shafts groping through the smoke;
        // three hold one bomber.
        for (n, &(base, bearing, tilt, sweep)) in self.lights.iter().enumerate() {
            let hold = n < 3;
            let dir = if hold {
                let wander_at = coned + v3(wander(t, n as f32) * 20.0, 0.0, wander(t, n as f32 + 2.0) * 20.0);
                let free = v3((bearing + t * sweep).cos() * tilt, 1.0, (bearing + t * sweep).sin() * tilt).normalize_or_zero();
                let k = ease(1.0 + n as f32 * 0.8, 3.5 + n as f32 * 0.8, t);
                lerp(free, (wander_at - base).normalize_or_zero(), k).normalize_or_zero()
            } else {
                let a = bearing + (t * sweep * 3.0 + n as f32).sin() * 0.5;
                v3(a.cos() * tilt * 1.8, 1.0, a.sin() * tilt * 1.8).normalize_or_zero()
            };
            let reach = if hold { (coned - base).length() + 300.0 } else { 7000.0 };
            let steps = 260;
            for j in 0..steps {
                let f = j as f32 / steps as f32;
                let d = reach * f;
                let p = base + dir * d;
                let fade = (1.0 - f).powf(0.7);
                let c = emit(&self.light, [3.0 * fade, 3.4 * fade, 4.0 * fade]);
                sprite(shot, p, 7.0 + d * 0.01, c, 0.05);
            }
            glow(shot, base, base + dir * reach, [90.0, 100.0, 120.0]);
        }
        // The coned bomber lit hard white from beneath.
        let cp = pose(&|t| go_ship(CONED, t), t);
        if t > 2.5 {
            let s = ease(2.5, 4.5, t);
            sprite(shot, cp.pos - v3(0.0, 2.0, 0.0), 30.0, emit(&self.light, [5.0 * s, 5.4 * s, 6.0 * s]), 0.35 * s);
        }
        // Flak: a flash, then a puff lit by the fire below.
        for (n, &(tb, p)) in self.bursts.iter().enumerate() {
            let age = t - tb;
            if !(0.0..8.0).contains(&age) {
                continue;
            }
            let n = n as u32 * 13;
            let grow = 1.0 - (-age * 1.8).exp();
            let fade = (1.0 - age / 8.0).powf(1.4);
            for j in 0..5u32 {
                let o = v3(hash(n + j) - 0.5, hash(n + j + 40) - 0.5, hash(n + j + 80) - 0.5) * (16.0 * grow + 1.0);
                sprite(shot, p + o + v3(3.0, 0.5, 1.0) * age, 6.0 + 20.0 * grow, [0.4, 0.35, 0.3], 0.8 * fade);
            }
            if age < 0.25 {
                let f = 1.0 - age / 0.25;
                sprite(shot, p, 18.0 + 40.0 * age, emit(&self.light, [24.0 * f, 11.0 * f, 3.0 * f]), 1.0);
                for j in 0..8u32 {
                    let d = v3(hash(n + j + 200) - 0.5, hash(n + j + 300) - 0.5, hash(n + j + 400) - 0.5).normalize_or_zero();
                    glow(shot, p, p + d * (8.0 + 80.0 * age), [3000.0 * f, 1300.0 * f, 350.0 * f]);
                }
            }
        }
        // Light flak climbing in slow strings.
        for g in 0..6u32 {
            let gun = v3(-2500.0 + hash(g) * 5000.0, 0.0, -2500.0 + hash(g + 9) * 4500.0);
            let aim = v3((hash(g + 3) - 0.5) * 0.5, 1.0, (hash(g + 5) - 0.5) * 0.5 + 0.35).normalize_or_zero();
            for k in 0..40u32 {
                let tk = (t / 0.18).floor() * 0.18 - k as f32 * 0.18;
                let age = t - tk;
                let sway = v3((tk * 0.7 + g as f32).sin() * 0.06, 0.0, (tk * 0.5 + g as f32).cos() * 0.06);
                let d = (aim + sway).normalize_or_zero();
                let at = gun + d * (age * 700.0);
                let fade = (1.0 - age / 7.2).max(0.0);
                glow(shot, at - d * 35.0, at, [900.0 * fade, 380.0 * fade, 90.0 * fade]);
            }
        }
        // Ash and sparks rising past the lens.
        for k in 0..120u32 {
            let ph = hash(k * 3) * 30.0;
            let life = 6.0 + hash(k * 3 + 1) * 4.0;
            let age = (t + ph) % life;
            let r = 60.0 + hash(k * 5) * 400.0;
            let a = hash(k * 7) * std::f32::consts::TAU;
            let p = eye + v3(a.cos() * r, -200.0 + age * 40.0, a.sin() * r + 150.0);
            let glowing = hash(k + 77) < 0.3;
            let c = if glowing { emit(&self.light, [8.0, 2.6, 0.5]) } else { [0.05, 0.04, 0.035] };
            sprite(shot, p, if glowing { 0.8 } else { 5.0 }, c, 0.6 * (1.0 - age / life));
        }
    }
}
