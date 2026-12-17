//! The intro: the air made visible. Two thousand tracers ride the world's
//! own wind field (the same `World::air` every wing panel samples): they
//! stream over the sea, climb the ridge's windward face and spiral up the
//! thermals under the cumulus. A peregrine crosses the view, folds from
//! spread wings to the stoop's teardrop and dives through them. Then the
//! tracers gather into the title.

use crate::camera::Cam;
use crate::colour::mix;
use crate::flight::Bird;
use crate::hud;
use crate::layer::{Layer, text_width};
use crate::raster::Eye;
use crate::scene::{Drawn, Scene};
use crate::species::PEREGRINE;
use crate::view::View;
use crate::world::World;
use glam::{Vec3, vec3};
use seed::Rng;
use window::font;

const TRACERS: usize = 1800;
pub const LENGTH: f32 = 16.0;

struct Tracer {
    p: Vec3,
    /// Where it was, a tenth of a second apart: its streamline.
    trail: [Vec3; 7],
    /// Screen position of its place in the title, 0..1 of the frame.
    letter: (f32, f32),
}

pub struct Intro {
    pub t: f32,
    tracers: Vec<Tracer>,
    centre: Vec3,
    falcon: Bird,
    rng: Rng,
    seed: u64,
    tick: f32,
    world_ground: f32,
    /// The camera keeps this far above the land under it.
    floor: f32,
}

fn title_points(word: &str) -> Vec<(f32, f32)> {
    let mut pts = Vec::new();
    let n = word.chars().count().max(1) as f32;
    for (i, ch) in word.chars().enumerate() {
        // The shared bitmap font's capitals: 7 rows, laid out on 8 (the
        // row under them is the gap a line leaves).
        let lit = font::glyph(ch)
            .into_iter()
            .enumerate()
            .flat_map(|(y, row)| {
                row.char_indices()
                    .filter(|&(_, dot)| dot == '#')
                    .map(move |(x, _)| (x, y))
            });
        for (x, y) in lit {
            let cell = font::ADVANCE as f32;
            let u = (i as f32 * cell + x as f32 + 0.5) / (n * cell - 1.0);
            let v = (y as f32 + 0.5) / 8.0;
            for (sx, sy) in [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)] {
                let u2 = u + sx / (n * cell - 1.0);
                let v2 = v + sy / 8.0;
                pts.push((0.12 + u2 * 0.76, 0.26 + v2 * 0.32));
            }
        }
    }
    pts
}

impl Intro {
    pub fn new(seed: u64, world: &World) -> Intro {
        let mut rng = Rng::new(seed ^ 0x1A7);
        let m = world.mouth();
        let centre = vec3(m.x, 0.0, (m.z + world.ridge_line(m.x)) * 0.5);
        let letters = title_points("EYRIE");
        let tracers = (0..TRACERS)
            .map(|i| {
                let p = centre + vec3(rng.range(-900.0, 900.0), 0.0, rng.range(-900.0, 900.0));
                let g = world.surface(p.x, p.z);
                let l = letters
                    .get(i % letters.len().max(1))
                    .copied()
                    .unwrap_or((0.5, 0.5));
                let jitter = (rng.range(-0.004, 0.004), rng.range(-0.006, 0.006));
                let q = vec3(p.x, g + rng.range(10.0, 260.0), p.z);
                Tracer {
                    p: q,
                    trail: [q; 7],
                    letter: (l.0 + jitter.0, l.1 + jitter.1),
                }
            })
            .collect();
        let falcon = Bird::new(PEREGRINE, centre + vec3(0.0, 300.0, 0.0), 0.0, 14.0);
        let world_ground = world.surface(centre.x, centre.z);
        Intro {
            t: 0.0,
            tracers,
            centre,
            falcon,
            rng,
            seed,
            tick: 0.0,
            world_ground,
            floor: world_ground,
        }
    }

    pub fn done(&self) -> bool {
        self.t >= LENGTH
    }

    fn camera(&self, t: f32) -> Cam {
        let a = 0.6 + t * 0.035;
        let r = 1300.0 - t * 30.0;
        let pos = self.centre + vec3(a.sin() * r, 0.0, a.cos() * r);
        let pos = vec3(
            pos.x,
            (self.world_ground + 420.0 - t * 8.0).max(self.floor + 140.0),
            pos.z,
        );
        Cam::from_axes(
            pos,
            self.centre + vec3(0.0, 120.0, 0.0) - pos,
            Vec3::Y,
            62.0,
        )
    }

    pub fn update(&mut self, dt: f32, world: &World) {
        self.t += dt;
        self.tick += dt;
        // Look ahead along the camera's path so it never sinks into a hill.
        let mut high = 0.0f32;
        for k in 0..6 {
            let p = self.camera(self.t + k as f32 * 0.5).pos;
            high = high.max(world.surface(p.x, p.z));
        }
        self.floor = if self.t <= dt {
            high
        } else {
            self.floor + (high - self.floor) * (1.0 - (-dt * 2.0).exp())
        };
        let shift = self.tick >= 0.1;
        if shift {
            self.tick = 0.0;
        }
        // The tracers ride the air, sped up eight times so the shape shows.
        for tr in &mut self.tracers {
            let u = world.air(tr.p);
            tr.p += u * (dt * 8.0);
            if shift {
                tr.trail.rotate_right(1);
                if let Some(f) = tr.trail.first_mut() {
                    *f = tr.p;
                }
            }
            let g = world.surface(tr.p.x, tr.p.z);
            let off = tr.p - self.centre;
            if tr.p.y < g + 2.0 || tr.p.y > 1500.0 || off.x.abs() > 1000.0 || off.z.abs() > 1000.0 {
                let p = self.centre
                    + vec3(
                        self.rng.range(-900.0, 900.0),
                        0.0,
                        self.rng.range(-900.0, 900.0),
                    );
                let ground = world.surface(p.x, p.z);
                tr.p = vec3(p.x, ground + self.rng.range(8.0, 200.0), p.z);
                tr.trail = [tr.p; 7];
            }
        }
        // The falcon: crosses spread, tucks, dives.
        let cam = self.camera(self.t);
        let k = ((self.t - 5.0) / 6.0).clamp(0.0, 1.0);
        let flat = vec3(cam.fwd.x, 0.0, cam.fwd.z).normalize_or_zero();
        let tuck = ((k - 0.3) / 0.35).clamp(0.0, 1.0);
        let dive = (k - 0.55).max(0.0) * 2.2;
        // Held a little ahead and below the camera, as if we fly with it;
        // then it folds and falls away into the valley.
        let sway = (self.t * 1.3).sin() * 1.2;
        let offset = cam.fwd * (7.5 + dive * dive * 140.0) - Vec3::Y * (1.2 + dive * dive * 120.0)
            + cam.right * sway;
        self.falcon.pos = cam.pos + offset;
        let dir = (flat * (1.0 - dive.min(1.0) * 0.8) - Vec3::Y * (0.08 + dive.min(1.0) * 1.2))
            .normalize_or_zero();
        self.falcon.vel = dir * (14.0 + dive * 70.0);
        self.falcon.up = (Vec3::Y - dir * Vec3::Y.dot(dir)).normalize_or_zero();
        self.falcon.tuck = tuck;
        self.falcon.alpha = 0.12 * (1.0 - tuck);
        self.falcon.flap = if k < 0.25 { 1.0 } else { 0.0 };
        self.falcon.flap_phase += dt * 4.6 * std::f32::consts::TAU;
        self.falcon.tele.cl = 0.9 * (1.0 - tuck);
        self.falcon.tele.airspeed = self.falcon.vel.length();
    }

    pub fn render(&mut self, frame: &mut Layer, view: &mut View, world: &World) {
        let t = self.t;
        let cam = self.camera(t);
        let show_falcon = (5.0..11.5).contains(&t);
        let drawn = [Drawn {
            bird: &self.falcon,
            pos: self.falcon.pos,
            mark: 0,
            carrying: false,
        }];
        let scene = Scene {
            world,
            cam: Cam::from_axes(cam.pos, cam.fwd, Vec3::Y, 62.0),
            birds: if show_falcon { &drawn } else { &[] },
            flock: &[],
            loose: &[],
            rings: &[],
            feathers: &[],
            speed: 0.0,
            stoop: 0.0,
            show_air: false,
            focus: self.centre,
            t,
            dusk: 0.15,
        };
        // Black, then the land rises out of the dark.
        let lift = (t / 2.5).clamp(0.0, 1.0);
        let land = 0.25 + 0.75 * ((t - 2.0) / 3.0).clamp(0.0, 1.0);
        let gather = seed::num::smoothstep(11.0, 13.5, t);
        view.exposure = lift * land * (1.0 - 0.55 * gather);
        view.render(frame.w, frame.h, &scene);
        let eye = Eye::new(&cam, frame.w, frame.h);
        let (w, h) = (frame.w as f32, frame.h as f32);
        let fade_in = (t / 1.5).clamp(0.0, 1.0);
        for (i, tr) in self.tracers.iter().enumerate() {
            let u = world.air(tr.p);
            let tail = tr.p - u * 2.5;
            let wv = u.y;
            let c = if wv > 0.25 {
                mix(0x5A6A80, 0xFFB050, (wv / 2.0).min(1.0))
            } else if wv < -0.25 {
                mix(0x5A6A80, 0x4090FF, (-wv / 1.2).min(1.0))
            } else {
                0x6A7890
            };
            let c = mix(0, c, fade_in * 0.85);
            if gather <= 0.0 {
                let mut prev = tr.p;
                for (k, q) in tr.trail.iter().enumerate() {
                    let fade = 1.0 - k as f32 / 7.0;
                    view.shot.line(prev, *q, mix(0, c, fade), true);
                    prev = *q;
                }
                let _ = tail;
                continue;
            }
            // Gathering: screen position eases from the world to the letter.
            let Some((x, y, _)) = eye.project(tr.p) else {
                continue;
            };
            let (lx, ly) = (tr.letter.0 * w, tr.letter.1 * h);
            let wob = (
                (t * 3.0 + i as f32).sin() * 0.6,
                (t * 2.3 + i as f32 * 0.7).cos() * 0.6,
            );
            let (sx, sy) = (
                x + (lx - x) * gather + wob.0 * gather,
                y + (ly - y) * gather + wob.1 * gather,
            );
            let bright = mix(c, 0xFFE8C0, gather);
            // Laid out for a 270-line frame; the frame is now the window, so
            // each stroke is scaled up and thickened to match.
            let px = (h / 270.0).max(1.0);
            let lx2 = sx - (u.x * 0.6 * (1.0 - gather) + 1.5 * gather) * px;
            for k in 0..px.round() as i32 {
                let o = k as f32;
                frame.line_add((sx, sy + o), (lx2, sy + o + u.y * 0.3 * px), bright);
            }
        }
        let _ = self.seed;
    }

    /// Captions, on the full-size window.
    pub fn captions(&self, out: &mut Layer, prompt: &str) {
        let u = hud::unit(out);
        let h = out.h as i32;
        let t = self.t;
        let lh = hud::line_height(u);
        let say = |out: &mut Layer, from: f32, to: f32, y: i32, s: &str, color: u32| {
            if t >= from && t < to {
                let a = ((t - from) / 0.5)
                    .min(1.0)
                    .min((to - t) / 0.5)
                    .clamp(0.0, 1.0);
                hud::centered(out, y, u, s, mix(0x000000, color, a));
            }
        };
        say(
            out,
            1.0,
            5.5,
            h - lh * 4,
            "EVERY LINE IS THE WIND",
            hud::INK,
        );
        say(
            out,
            2.5,
            5.5,
            h - lh * 3,
            "warm rises in the thermals, blue sinks, the ridge lifts the sea breeze",
            hud::DIM,
        );
        say(
            out,
            6.0,
            11.0,
            h - lh * 4,
            "SPREAD WINGS: LIFT TO CLIMB",
            hud::INK,
        );
        say(
            out,
            8.0,
            11.0,
            h - lh * 3,
            "TUCKED: 0.0015 m2 OF DRAG, 89 m/s, 320 km/h",
            hud::GOLD,
        );
        say(
            out,
            12.5,
            30.0,
            h - lh * 4,
            "A BIRD FLIGHT SIM WHERE THE AIR IS REAL",
            hud::INK,
        );
        say(
            out,
            13.5,
            30.0,
            h - lh * 3,
            &format!("\"{prompt}\""),
            hud::DIM,
        );
        if t > 1.0 {
            let c = mix(0, hud::DIM, ((t - 1.0) / 1.0).min(1.0) * 0.8);
            let s = "ANY KEY TO SKIP";
            let scale = (u - 1).max(1);
            let x = out.w as i32 - text_width(s, scale) - 6 * scale;
            hud::text(out, x, 6 * scale, scale, s, c);
        }
    }
}
