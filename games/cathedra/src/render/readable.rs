//! Whether the town's rooms can be read: a measure, made without a GPU, of
//! how much of the floor indoors is lit so little that its texture is lost.
//!
//! READABLE, as it is meant here: a place on a floor is readable when the
//! floor's texture still shows as at least two different palette colours
//! there, so that its boards, flags or courses can be told apart. That is:
//! of the texture's colours that each cover a twentieth of it or more, lit
//! as the shaders light them (light.wgsl, scene.wgsl, relight.wgsl: the
//! probes' light, the key light, the flames, the light counted in steps),
//! opened by the eye's exposure and pressed to the palette (post.wgsl), at
//! least two come out as different colours. A floor pressed to one colour
//! (ink, most often) is unreadable.
//!
//! The measure builds a kind on a lot of its own between neighbours and
//! across a street, bakes the real probes over it (probe.rs), and does on
//! the CPU what the scene's shader does at points of every room's floor;
//! where the GPU reads a shadow map (the key light's, a flame's) a ray is
//! traced instead. A flame is taken at the lowest of its three strengths.

use super::probe::{self, CELL, RAYS, Region};
use super::trace::{Tracer, Tri};
use super::{light, pixel, post};
use crate::kinds::{self, Built, District, Kind, Lot};
use crate::sky::{Lights, Sky};
use crate::world::{Drawn, Piece};
use glam::{Vec2, Vec3};
use gothic::room::{Room, RoomKind};
use gothic::stone::{Builder, Light, Mesh, Vertex, mat};
use std::collections::HashMap;
use std::sync::Arc;

/// The hours looked at: noon, dusk, midnight.
const HOURS: [f32; 3] = [12.0, 17.5, 0.0];

/// A 16-bit float back as a number.
fn whole(h: u16) -> f32 {
    let (sign, exp, frac) = (h >> 15, i32::from((h >> 10) & 31), f32::from(h & 1023));
    let v = if exp == 0 {
        0.0
    } else {
        (1.0 + frac / 1024.0) * 2f32.powi(exp - 15)
    };
    if sign == 1 { -v } else { v }
}

/// An upward face of a building: its corners, what it is made of, its own colour.
struct Floor {
    at: [Vec3; 3],
    kind: u8,
    tint: [u8; 4],
}

/// A building alone on its lot, as the light sees it.
struct Stand {
    tracer: Tracer,
    probes: probe::Probes,
    lights: Vec<Light>,
    floors: Vec<Floor>,
    rooms: Vec<Room>,
}

fn append(vertices: &mut Vec<Vertex>, indices: &mut Vec<u32>, m: &Mesh) {
    let base = vertices.len() as u32;
    vertices.extend_from_slice(&m.vertices);
    indices.extend(m.indices.iter().map(|i| i + base));
}

fn stand(kind: Kind, lot: &Lot, built: Built) -> Stand {
    let size = lot.size;
    // The ground round it, and (in a row of houses) the neighbours on
    // both sides, the houses across the street and those behind the yard.
    let mut b = Builder::default();
    b.of(mat::PAVING);
    for (lo, hi) in kinds::ground(Vec2::splat(-70.0), size + Vec2::splat(70.0), &built.pits) {
        b.sheet(|b| {
            b.quad(
                Vec3::new(lo.x, 0.0, lo.y),
                Vec3::new(lo.x, 0.0, hi.y),
                Vec3::new(hi.x, 0.0, hi.y),
                Vec3::new(hi.x, 0.0, lo.y),
            );
        });
    }
    if !kind.stands_free() {
        b.of(mat::STONE);
        b.block(Vec3::new(-9.0, 0.0, 0.0), Vec3::new(-0.05, 8.0, size.y));
        b.block(
            Vec3::new(size.x + 0.05, 0.0, 0.0),
            Vec3::new(size.x + 9.0, 8.0, size.y),
        );
        b.block(
            Vec3::new(-40.0, 0.0, -20.0),
            Vec3::new(size.x + 40.0, 8.0, -10.0),
        );
        b.block(
            Vec3::new(-40.0, 0.0, size.y + 6.0),
            Vec3::new(size.x + 40.0, 8.0, size.y + 14.0),
        );
    }
    let (mut vertices, mut indices) = (Vec::new(), Vec::new());
    for m in [
        &built.stone,
        &built.trim,
        &built.inside.stone,
        &built.inside.trim,
        &b.stone,
    ] {
        append(&mut vertices, &mut indices, m);
    }
    let stone = indices.len() as u32;
    append(&mut vertices, &mut indices, &built.glass);
    append(&mut vertices, &mut indices, &built.inside.glass);
    let (lo, hi) = (
        Vec3::splat(-80.0),
        Vec3::new(size.x + 80.0, 90.0, size.y + 80.0),
    );
    let piece = |indices: std::ops::Range<u32>| Piece {
        indices,
        base: 0,
        centre: (lo + hi) * 0.5,
        radius: (hi - lo).length(),
    };
    let corner = |i: u32| vertices.get(i as usize).copied();
    let mut tris = Vec::new();
    let mut floors = Vec::new();
    for (n, t) in indices.as_chunks::<3>().0.iter().enumerate() {
        let (Some(a), Some(b), Some(c)) = (corner(t[0]), corner(t[1]), corner(t[2])) else {
            continue;
        };
        let at: [Vec3; 3] = [a.pos.into(), b.pos.into(), c.pos.into()];
        let glass = (n as u32 * 3 >= stone).then(|| probe::glass_tint(a.mat, a.tint));
        // (What glows casts no shadow, as maps.wgsl draws the light's maps.)
        if a.mat[0] != mat::GLOW {
            tris.push(Tri::new(at, glass));
        }
        let up = (at[1] - at[0]).cross(at[2] - at[0]).normalize_or_zero();
        // (A floor or a step: not a stand's iron, a candle, cloth or a flame.)
        let fitting = matches!(a.mat[0], mat::IRON | mat::WAX | mat::CLOTH | mat::GLOW);
        if glass.is_none() && up.y > 0.7 && !fitting {
            floors.push(Floor {
                at,
                kind: a.mat[0],
                tint: a.tint,
            });
        }
    }
    let mut lights = built.lights.clone();
    lights.extend(built.inside.lights.iter().copied());
    let top = built.rooms.iter().map(|r| r.hi.y).fold(8.0f32, f32::max);
    let grid_lo = Vec3::new(-8.0, light::PROBES_FOOT, -8.0);
    let dims = [
        ((size.x + 16.0) / CELL).ceil() as u32,
        (((top + 8.0 - light::PROBES_FOOT) / CELL).ceil() as u32).min(probe::DIMS[1]),
        ((size.y + 16.0) / CELL).ceil() as u32,
    ];
    let drawn = Drawn {
        stone: vec![piece(0..stone)],
        glass: vec![piece(stone..indices.len() as u32)],
        vertices,
        indices,
        lo,
        hi,
    };
    let probes = probe::bake(&Region {
        lo: grid_lo,
        dims,
        parts: vec![Arc::new(drawn)],
        lights: lights.clone(),
    });
    Stand {
        tracer: Tracer::new(tris),
        probes,
        lights,
        floors,
        rooms: built.rooms,
    }
}

/// The light of one hour over a building: the shaders' sums, on the CPU.
struct Hour<'a> {
    stand: &'a Stand,
    sky: Lights,
    /// The probes' light, each made when first asked for (relight.wgsl).
    probes: HashMap<usize, [f32; 4]>,
    stack: Vec<u32>,
}

impl Hour<'_> {
    /// The key light reaching `p` (sun.wgsl's `sunlight`, by a ray):
    /// none behind stone, the glass's colour behind a window.
    fn sunlight(&mut self, p: Vec3) -> Vec3 {
        let (mut tint, mut gone) = (Vec3::ONE, 0.0);
        for _ in 0..4 {
            let from = p + self.sky.key * gone;
            match self
                .stand
                .tracer
                .hit(from, self.sky.key, 300.0, &mut self.stack)
            {
                None => return tint,
                Some(h) => match h.tint {
                    // (maps.wgsl: a pane's light is brighter than the pane looks.)
                    Some(glass) => {
                        tint *= (glass * 1.5 + glass * glass).min(Vec3::ONE);
                        gone += h.far + 0.02;
                    }
                    None => return Vec3::ZERO,
                },
            }
        }
        Vec3::ZERO
    }

    fn sheet(&self, sheet: usize, i: usize) -> [f32; 4] {
        let four = self
            .stand
            .probes
            .sheets
            .get(sheet)
            .and_then(|s| s.get(i * 4..i * 4 + 4));
        std::array::from_fn(|k| four.and_then(|f| f.get(k)).map_or(0.0, |&h| whole(h)))
    }

    /// Probe `[x, y, z]`'s light now, and how open to the sky it is (relight.wgsl).
    fn probe(&mut self, [x, y, z]: [usize; 3]) -> [f32; 4] {
        let [nx, _, nz] = self.stand.probes.dims.map(|v| v as usize);
        let i = x + z * nx + y * nx * nz;
        if let Some(v) = self.probes.get(&i) {
            return *v;
        }
        let middle = self.stand.probes.lo + (Vec3::new(x as f32, y as f32, z as f32) + 0.5) * CELL;
        let mut back = Vec3::ZERO;
        for r in 0..RAYS {
            let h = self.sheet(r, i);
            if h[3] > 0.5 {
                back += self.sunlight(middle + Vec3::new(h[0], h[1], h[2]));
            }
        }
        let (sky, flames) = (self.sheet(RAYS, i), self.sheet(RAYS + 1, i));
        // (relight.wgsl's sum.)
        let v = Vec3::new(sky[0], sky[1], sky[2]) * self.sky.sky_colour
            + back / RAYS as f32 * self.sky.key_colour * light::STONE_BACK
            + Vec3::new(flames[0], flames[1], flames[2]) * light::FLAME_FILL
            + (self.sky.sky_colour * light::SHUT_SKY + light::SHUT_AIR)
                * (1.0 - sky[3] * 3.0).clamp(0.0, 1.0);
        let v = [v.x, v.y, v.z, sky[3]];
        self.probes.insert(i, v);
        v
    }

    /// The probes' light at `p` (light.wgsl's `probe`, the whole of it):
    /// blended between the eight round it; beyond the grid's sides the
    /// open ground's light under the sky, and that blended in over the
    /// first 16 m inside them.
    fn ambient(&mut self, p: Vec3) -> [f32; 4] {
        let open = self.sky.sky_colour + self.sky.key_colour * light::STONE_BACK * light::OPEN_BACK;
        let open_ground = [open.x, open.y, open.z, 1.0];
        let lo = self.stand.probes.lo;
        let size = Vec3::from(self.stand.probes.dims.map(|v| v as f32)) * CELL;
        // Metres inside the grid's nearest side.
        let (near, far) = (p - lo, lo + size - p);
        let inside = near.x.min(far.x).min(near.z.min(far.z));
        if inside <= 0.0 {
            return open_ground;
        }
        let within = (inside / 16.0).clamp(0.0, 1.0);
        let probes = self.sampled(p);
        std::array::from_fn(|k| {
            let (a, b) = (open_ground.get(k), probes.get(k));
            a.zip(b).map_or(0.0, |(a, b)| a + (b - a) * within)
        })
    }

    /// The probes' light at `p`, blended between the eight round it (the
    /// GPU's own blend of the probes' texture, held at its edges).
    fn sampled(&mut self, p: Vec3) -> [f32; 4] {
        let dims = self.stand.probes.dims.map(|v| v as usize);
        let q = ((p - self.stand.probes.lo) / CELL - 0.5).to_array();
        let cell: [(usize, usize, f32); 3] = std::array::from_fn(|k| {
            let (v, n) = (
                q.get(k).copied().unwrap_or(0.0),
                dims.get(k).copied().unwrap_or(1).max(1),
            );
            let low = v.floor();
            let at = |f: f32| (f.max(0.0) as usize).min(n - 1);
            (at(low), at(low + 1.0), (v - low).clamp(0.0, 1.0))
        });
        let [(x0, x1, tx), (y0, y1, ty), (z0, z1, tz)] = cell;
        let mut sum = [0.0f32; 4];
        for (x, wx) in [(x0, 1.0 - tx), (x1, tx)] {
            for (y, wy) in [(y0, 1.0 - ty), (y1, ty)] {
                for (z, wz) in [(z0, 1.0 - tz), (z1, tz)] {
                    let v = self.probe([x, y, z]);
                    for (s, v) in sum.iter_mut().zip(v) {
                        *s += v * wx * wy * wz;
                    }
                }
            }
        }
        sum
    }

    /// Whether the flame `l` is seen from a face at `p` looking along `n`,
    /// by the ray its light comes by (light.wgsl's `lamp_light`: from just
    /// off the face, further off the further the flame, to the flame).
    fn sees(&mut self, l: &Light, p: Vec3, n: Vec3) -> bool {
        let far = (l.pos - p).length();
        let from = p + n * (0.06 + far * 0.02);
        let toward = l.pos - from;
        let reach = toward.length();
        reach < 1e-3
            || self
                .stand
                .tracer
                .hit(from, toward / reach, reach - 0.1, &mut self.stack)
                .is_none_or(|h| h.tint.is_some())
    }

    /// The flames' light on a face at `p` looking along `n` (light.wgsl's `lamp_light`).
    fn lamps(&mut self, p: Vec3, n: Vec3) -> Vec3 {
        let mut sum = Vec3::ZERO;
        let stand = self.stand;
        for l in &stand.lights {
            let to = l.pos - p;
            let far = to.length();
            if far >= l.radius || far < 1e-3 || !self.sees(l, p, n) {
                continue;
            }
            let facing = n.dot(to / far).max(0.0) * 0.85 + 0.15;
            // (light.wgsl's pool: it fades by `FADE`.)
            let reach = (1.0 - far / l.radius.max(0.01)).max(0.0);
            let pool = reach * reach / (1.0 + far * far * light::FADE);
            sum += l.colour * light::LAMP_GAIN * (pool * facing * 0.86);
        }
        sum
    }

    /// How far the nearest flame a floor at `p` sees is, by the ray its
    /// light comes by ([`Hour::sees`]): a flame behind a wall lights
    /// nothing here.
    fn nearest_flame(&mut self, p: Vec3) -> f32 {
        let mut near = f32::INFINITY;
        let stand = self.stand;
        for l in &stand.lights {
            let far = l.pos.distance(p);
            if far < near && self.sees(l, p, Vec3::Y) {
                near = far;
            }
        }
        near
    }

    /// The light on a floor at `p`, counted in steps, as the eye indoors
    /// takes it (scene.wgsl's `fs`, then the exposure).
    fn seen(&mut self, p: Vec3) -> Vec3 {
        let n = Vec3::Y;
        let ambient = self.ambient(p + n * 1.6);
        let facing = (n.dot(self.sky.key).max(0.0) * light::FACINGS + 0.5).floor() / light::FACINGS;
        let up = n.y.max(0.0);
        let ground = self.sky.key_colour * self.sky.key.y.max(0.0) + self.sky.sky_colour;
        let mut lit = Vec3::new(ambient[0], ambient[1], ambient[2])
            * (light::HEMI_LOW + (1.0 - light::HEMI_LOW) * up)
            + ground * light::STONE_BACK * (light::GROUND_BACK * (1.0 - up) * ambient[3])
            + self.sky.key_colour * self.sunlight(p + n * 0.07) * facing
            + self.lamps(p, n);
        // Brighter by a step or not at all.
        let level = lit.max_element();
        lit *= (level * light::STEPS + 0.5).floor() / light::STEPS / level.max(1e-4);
        lit * post::shown(crate::game::exposure(true, self.sky.night))
    }
}

/// The palette colours a floor of `kind` (tinted `tint`) shows under
/// `light`, of those that cover a twentieth of its texture or more.
fn shown(textures: &[pixel::Texture], kind: u8, tint: [u8; 4], light: Vec3) -> Vec<u8> {
    let name = pixel::KINDS
        .iter()
        .find(|(k, _)| *k == kind)
        .map_or("ASHLAR", |(_, n)| n);
    let layer = pixel::LAYERS.iter().position(|l| *l == name).unwrap_or(0);
    let Some(t) = textures.get(layer) else {
        return Vec::new();
    };
    let luma = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let mut share = [0usize; 64];
    let (mut all, mut mean) = (0usize, 0.0f32);
    for &c in t.texels.iter().filter(|&&c| c != pixel::CLEAR) {
        if let Some(s) = share.get_mut(c as usize) {
            *s += 1;
        }
        all += 1;
        mean += luma(pixel::linear(c));
    }
    let mean = mean / all.max(1) as f32;
    let own = (tint[0] != 255 || tint[1] != 255 || tint[2] != 255)
        .then(|| Vec3::new(f32::from(tint[0]), f32::from(tint[1]), f32::from(tint[2])) / 255.0);
    let mut out = Vec::new();
    for (c, _) in share
        .iter()
        .enumerate()
        .filter(|(_, n)| **n * 20 >= all.max(1))
    {
        let texel = pixel::linear(c as u8);
        let albedo = match own {
            // (scene.wgsl's `fs` takes a tint to light by the 2.2 power.)
            Some(own) => own.powf(2.2) * (luma(texel) / mean).clamp(0.35, 1.8),
            None => Vec3::from(texel),
        };
        let lit = (albedo * light).clamp(Vec3::ZERO, Vec3::ONE).to_array();
        // (post.wgsl: the screen's curve, a 32-step table, the nearest colour.)
        let e = lit.map(|v| (seed::num::linear_to_srgb(v) * 31.0).round() / 31.0);
        let pressed = pixel::nearest(e);
        if !out.contains(&pressed) {
            out.push(pressed);
        }
    }
    out
}

/// A room's floor at one hour: square metres looked at, of them
/// unreadable, and the light on them (as the eye takes it) times their area.
#[derive(Clone, Copy, Default)]
struct Area {
    all: f32,
    lost: f32,
    light: f32,
}

impl Area {
    fn add(&mut self, other: Area) {
        self.all += other.all;
        self.lost += other.lost;
        self.light += other.light;
    }

    /// The mean light on the floor.
    fn mean(self) -> f32 {
        self.light / self.all.max(1e-3)
    }
}

/// What the measure found.
struct Report {
    /// The share of the floor indoors unreadable at noon, dusk and midnight, in hundredths.
    unreadable: [f32; 3],
    /// The floor of each kind of room, at each hour.
    by_room: HashMap<RoomKind, [Area; 3]>,
    /// Each kind at midnight, flame by flame.
    pools: Vec<Pools>,
}

/// A kind's flames at midnight.
struct Pools {
    kind: Kind,
    /// Whether it has rooms indoors at all, and floor to look at in them.
    indoor: bool,
    sampled: bool,
    /// Each flame in a room indoors, of every lot looked at.
    flames: Vec<Flame>,
    /// Its floor further than `FAR` from every flame it sees.
    far: Area,
}

/// One flame's pool: how many places on its room's floor lie round the
/// floor under it within `NEAR`, those of them that see it, and its heart.
#[derive(Default)]
struct Flame {
    sampled: usize,
    seen: Area,
    /// Its heart: of the places that see it, those within `HEART` of the
    /// floor under it.
    heart: Area,
    /// How high it hangs over the floor under it.
    high: f32,
}

/// The floor of a flame's room this far round the floor under it, seeing
/// it, is in its pool...
const NEAR: f32 = 2.0;
/// ...and its heart is the part of that within this of the floor under
/// it, judged by the light over that area as a whole (one bright place
/// can lie in a dim pool, and the pool's rim is its fall into the dark).
/// A metre round is the bright footprint a candle or a lantern throws
/// where one would read or work by it: the floor of a table's end, of a
/// step, of the space before a sconce.
const HEART: f32 = NEAR * 0.5;
/// ...and the floor this far from every flame it sees is out of all of them.
const FAR: f32 = 6.0;

/// Places on a room's floor (a grid of at most about 60), each with the
/// floor's kind and tint and the square metres it stands for.
fn places(stand: &Stand, room: &Room, stack: &mut Vec<u32>) -> Vec<(Vec3, u8, [u8; 4], f32)> {
    let size = room.hi - room.lo;
    let step = (size.x * size.z / 60.0).sqrt().clamp(0.7, 4.0);
    let (nx, nz) = (
        (size.x / step).floor().max(1.0) as usize,
        (size.z / step).floor().max(1.0) as usize,
    );
    let m2 = size.x * size.z / (nx * nz) as f32;
    let mut out = Vec::new();
    for iz in 0..nz {
        for ix in 0..nx {
            let (x, z) = (
                room.lo.x + (ix as f32 + 0.5) * size.x / nx as f32,
                room.lo.z + (iz as f32 + 0.5) * size.z / nz as f32,
            );
            if let Some((p, kind, tint)) =
                floor_at(stand, (room.lo.y - 0.6, room.lo.y + 0.3), x, z, stack)
            {
                out.push((p, kind, tint, m2));
            }
        }
    }
    out
}

/// Each flame in a room with its pool: the places on the room's own floor
/// round the floor under it, out to `NEAR` from there (a lamp hung high
/// lights the floor under it), each standing for its share of the ring. (A grid of the whole floor can miss a flame's pool.)
fn round_flames(
    stand: &Stand,
    room: &Room,
    stack: &mut Vec<u32>,
) -> Vec<(Light, Vec<(Vec3, f32)>)> {
    const RINGS: usize = 3;
    const ROUND: usize = 8;
    // (Only places over the room's own ground: not through a doorway or
    // across a partition into the next room.)
    let inside = |x: f32, z: f32| {
        (room.lo.x..=room.hi.x).contains(&x) && (room.lo.z..=room.hi.z).contains(&z)
    };
    // (What it lights is the floor under it: the room's floor, or on a
    // stair the step under it.)
    // (On a stair, its steps; elsewhere the room's own floor, not a table
    // top or a shelf.)
    let stair = room.kind == RoomKind::TowerStair;
    let floor = |x: f32, z: f32, under: f32, stack: &mut Vec<u32>| {
        let top = if stair {
            under
        } else {
            (room.lo.y + 0.3).min(under)
        };
        inside(x, z)
            .then(|| floor_at(stand, (room.lo.y - 0.6, top), x, z, stack))
            .flatten()
            .map(|(p, ..)| p)
    };
    let mut out = Vec::new();
    for l in stand.lights.iter().filter(|l| room.holds(l.pos)) {
        let (x, z) = (l.pos.x, l.pos.z);
        let under = l.pos.y - 0.3;
        let mut places: Vec<(Vec3, f32)> = floor(x, z, under, stack)
            .map(|p| (p, 0.1))
            .into_iter()
            .collect();
        for ring in 1..=RINGS {
            let r = NEAR * ring as f32 / RINGS as f32;
            let m2 = std::f32::consts::TAU * r * (NEAR / RINGS as f32) / ROUND as f32;
            for i in 0..ROUND {
                let a = std::f32::consts::TAU * i as f32 / ROUND as f32;
                if let Some(p) = floor(x + r * a.cos(), z + r * a.sin(), under, stack) {
                    places.push((p, m2));
                }
            }
        }
        out.push((*l, places));
    }
    out
}

/// The room's floor at `x`, `z`: the highest upward face there near the
/// room's floor, under a roof and not inside a wall, a pier or a chest.
fn floor_at(
    stand: &Stand,
    (lo, hi): (f32, f32),
    x: f32,
    z: f32,
    stack: &mut Vec<u32>,
) -> Option<(Vec3, u8, [u8; 4])> {
    let mut best: Option<(f32, u8, [u8; 4])> = None;
    for f in &stand.floors {
        let [a, b, c] = f.at;
        let cross = |p: Vec3, q: Vec3| (q.x - p.x) * (z - p.z) - (q.z - p.z) * (x - p.x);
        let (d0, d1, d2) = (cross(a, b), cross(b, c), cross(c, a));
        if (d0 < 0.0 || d1 < 0.0 || d2 < 0.0) && (d0 > 0.0 || d1 > 0.0 || d2 > 0.0) {
            continue;
        }
        let n = (b - a).cross(c - a);
        if n.y.abs() < 1e-6 {
            continue;
        }
        let y = a.y - (n.x * (x - a.x) + n.z * (z - a.z)) / n.y;
        if y > lo && y < hi && best.is_none_or(|b| y > b.0) {
            best = Some((y, f.kind, f.tint));
        }
    }
    let (y, kind, tint) = best?;
    let p = Vec3::new(x, y, z);
    let over = stand.tracer.hit(p + Vec3::Y * 0.03, Vec3::Y, 200.0, stack);
    over.is_some_and(|h| !h.back).then_some((p, kind, tint))
}

/// The table: for every kind with rooms indoors, at each hour, how much
/// floor was looked at and how much of it is unreadable; then the worst
/// rooms. Gives back the share unreadable at each hour, of all the floor.
fn measure(seeds: u64) -> Report {
    measure_with(seeds, Kind::ALL, &kinds::build)
}

/// [`measure`], of `kinds` only, each lot built by `build`.
fn measure_with(seeds: u64, kinds: &[Kind], build: &dyn Fn(Kind, &Lot) -> Built) -> Report {
    let textures = pixel::textures();
    let mut pools = Vec::new();
    let mut total = [Area::default(); 3];
    let mut by_room: HashMap<RoomKind, [Area; 3]> = HashMap::new();
    let mut worst: Vec<(f32, String)> = Vec::new();
    eprintln!(
        "kind             rooms  floor m2   noon   dusk  midnight   (share of floor unreadable)"
    );
    for &kind in kinds {
        let need = kind.need();
        let mut of_kind = [Area::default(); 3];
        let (mut flames, mut far, mut indoor) = (Vec::new(), Area::default(), false);
        let mut rooms = 0;
        for seed in 0..seeds {
            let t = if seeds > 1 {
                seed as f32 / (seeds - 1) as f32
            } else {
                0.5
            };
            let lot = Lot {
                size: need.min + (need.max - need.min) * t,
                seed: seed + 1,
                district: District::ALL
                    .get(seed as usize % District::ALL.len())
                    .copied()
                    .unwrap_or_default(),
            };
            let stand = stand(kind, &lot, build(kind, &lot));
            let mut stack = Vec::new();
            let floors: Vec<_> = stand
                .rooms
                .iter()
                .filter(|r| r.kind.indoors())
                .map(|r| (r, places(&stand, r, &mut stack)))
                .filter(|(_, p)| !p.is_empty())
                .collect();
            let pools: Vec<_> = stand
                .rooms
                .iter()
                .filter(|r| r.kind.indoors())
                .flat_map(|r| round_flames(&stand, r, &mut stack))
                .collect();
            indoor |= stand.rooms.iter().any(|r| r.kind.indoors());
            rooms += floors.len();
            for (h, hour) in HOURS.into_iter().enumerate() {
                let mut at = Hour {
                    stand: &stand,
                    sky: Sky::new(hour).lights(),
                    probes: HashMap::new(),
                    stack: Vec::new(),
                };
                // Each flame's pool: the places round it in its room that
                // see it.
                if hour == 0.0 {
                    for (l, places) in &pools {
                        let mut pool = Flame {
                            sampled: places.len(),
                            high: places.first().map_or(0.0, |(p, _)| l.pos.y - p.y),
                            ..Flame::default()
                        };
                        let under = Vec2::new(l.pos.x, l.pos.z);
                        for (p, m2) in places {
                            if at.sees(l, *p, Vec3::Y) {
                                let light = at.seen(*p);
                                let here = Area {
                                    all: *m2,
                                    lost: 0.0,
                                    light: light.max_element() * m2,
                                };
                                pool.seen.add(here);
                                if Vec2::new(p.x, p.z).distance(under) <= HEART {
                                    pool.heart.add(here);
                                }
                            }
                        }
                        flames.push(pool);
                    }
                }
                for (room, places) in &floors {
                    let mut area = Area::default();
                    for &(p, floor, tint, m2) in places {
                        let light = at.seen(p);
                        let lost = if shown(&textures, floor, tint, light).len() < 2 {
                            m2
                        } else {
                            0.0
                        };
                        let here = Area {
                            all: m2,
                            lost,
                            light: light.max_element() * m2,
                        };
                        area.add(here);
                        // Out of every pool: far from every flame it sees.
                        if hour == 0.0 && at.nearest_flame(p) >= FAR {
                            far.add(here);
                        }
                    }
                    for sum in [
                        total.get_mut(h),
                        of_kind.get_mut(h),
                        by_room.entry(room.kind).or_default().get_mut(h),
                    ]
                    .into_iter()
                    .flatten()
                    {
                        sum.add(area);
                    }
                    if area.lost > 0.0 {
                        worst.push((
                            area.lost,
                            format!(
                                "{:>5.1} of {:>6.1} m2 lost at {hour:>4}: {} (lot {}) {} ({:?}), light there {:.3}",
                                area.lost,
                                area.all,
                                kind.name(),
                                seed + 1,
                                room.name,
                                room.kind,
                                area.mean(),
                            ),
                        ));
                    }
                }
            }
        }
        pools.push(Pools {
            kind,
            indoor,
            sampled: rooms > 0,
            flames,
            far,
        });
        if rooms > 0 {
            let share = of_kind.map(|a| 100.0 * a.lost / a.all.max(1e-3));
            eprintln!(
                "{:<16} {rooms:>5} {:>9.0} {:>5.1}% {:>5.1}% {:>8.1}%",
                kind.name(),
                of_kind.first().map_or(0.0, |a| a.all),
                share[0],
                share[1],
                share[2],
            );
        }
    }
    eprintln!("\nby room:                         unreadable          mean light on the floor");
    let mut kinds: Vec<_> = by_room.iter().collect();
    kinds.sort_by(|a, b| format!("{:?}", a.0).cmp(&format!("{:?}", b.0)));
    for (kind, areas) in kinds {
        let share = areas.map(|a| 100.0 * a.lost / a.all.max(1e-3));
        let mean = areas.map(Area::mean);
        eprintln!(
            "{:<16} {:>15.0} {:>5.1}% {:>5.1}% {:>8.1}%   {:.3} {:.3} {:.3} (midnight {:.0}% of noon)",
            format!("{kind:?}"),
            areas.first().map_or(0.0, |a| a.all),
            share[0],
            share[1],
            share[2],
            mean[0],
            mean[1],
            mean[2],
            100.0 * mean[2] / mean[0].max(1e-3),
        );
    }
    let share = total.map(|a| 100.0 * a.lost / a.all.max(1e-3));
    eprintln!(
        "{:<16} {:>15.0} {:>5.1}% {:>5.1}% {:>8.1}%",
        "ALL",
        total.first().map_or(0.0, |a| a.all),
        share[0],
        share[1],
        share[2],
    );
    worst.sort_by(|a, b| b.0.total_cmp(&a.0));
    eprintln!("\nthe worst rooms:");
    for (_, line) in worst.iter().take(24) {
        eprintln!("  {line}");
    }
    Report {
        unreadable: share,
        by_room,
        pools,
    }
}

/// Every room one can walk into can be read: by day and at dusk none of
/// the floor indoors is pressed to a single colour, and at midnight (a
/// moon two days from full, the flames lit) next to none. And night
/// inside is night: a nave's floor, and a house's rooms', get at most
/// `NIGHT` of noon's light at midnight; and each kind with rooms indoors
/// has its floor looked at and flames in them, and every flame has floor
/// of its own room round it that sees it, a pool with at least `POOL`
/// times the light of its kind's floor out of every pool (but those
/// [`POOLLESS`] lists, each exactly as it fails).
#[test]
fn rooms_are_readable_and_dark_at_night() {
    readable(1);
}

/// On `seeds` lots of every kind: one of the middle size, or its smallest
/// and its largest.
fn readable(seeds: u64) {
    let started = std::time::Instant::now();
    let report = measure(seeds);
    eprintln!("measured in {:.1} s", started.elapsed().as_secs_f32());
    let [noon, dusk, midnight] = report.unreadable;
    assert!(
        noon <= NOON,
        "{noon} % of the floor indoors is unreadable at noon"
    );
    assert!(
        dusk <= DUSK,
        "{dusk} % of the floor indoors is unreadable at dusk"
    );
    assert!(
        midnight <= MIDNIGHT,
        "{midnight} % of the floor indoors is unreadable at midnight"
    );
    for kind in [RoomKind::Nave, RoomKind::Chamber, RoomKind::Kitchen] {
        let [noon, _, midnight] = report
            .by_room
            .get(&kind)
            .map_or([0.0; 3], |a| a.map(Area::mean));
        assert!(
            noon > 0.0 && midnight <= NIGHT * noon,
            "a {kind:?}'s floor at midnight has {midnight:.3} of light, noon {noon:.3}: night is not dark"
        );
    }
    // Each kind's own pools (an average over all of them once hid the
    // kinds that had none), its fault matched exactly to its listing.
    let mut wrong = Vec::new();
    for k in &report.pools {
        let far = k.far.mean();
        let mut faults = std::collections::BTreeSet::new();
        if k.indoor && !k.sampled {
            faults.insert(Dark::Unmeasured);
        } else if k.indoor && k.flames.is_empty() {
            faults.insert(Dark::Unlit);
        }
        for f in &k.flames {
            faults.insert(if f.sampled == 0 {
                Dark::Unsampled
            } else if f.seen.all == 0.0 {
                Dark::Unseen
            } else if f.heart.mean() < POOL * far {
                Dark::Dim
            } else {
                continue;
            });
        }
        let pooled = k.flames.iter().fold(Area::default(), |mut a, f| {
            a.add(f.seen);
            a
        });
        eprintln!(
            "{:<16} {} flames, pool {:.3}, out of every pool {far:.3} ({:.2}x): {faults:?}",
            format!("{:?}", k.kind),
            k.flames.len(),
            pooled.mean(),
            pooled.mean() / far.max(1e-3)
        );
        let listed: std::collections::BTreeSet<Dark> = POOLLESS
            .iter()
            .filter(|p| p.0 == k.kind)
            .flat_map(|p| p.1.iter().copied())
            .collect();
        if faults != listed {
            wrong.push(format!(
                "{:?}: {faults:?}, POOLLESS says {listed:?}",
                k.kind
            ));
        }
    }
    assert!(wrong.is_empty(), "at midnight:\n{}", wrong.join("\n"));
}

/// How a kind's rooms fail to be night inside with flames in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Dark {
    /// It has rooms indoors, but none of their floor was looked at.
    Unmeasured,
    /// No flame stands in any of its rooms indoors.
    Unlit,
    /// A flame stands over none of its room's floor.
    Unsampled,
    /// A flame's room's floor round it sees none of it.
    Unseen,
    /// A flame's pool's heart, as a whole, is less than `POOL` times as
    /// bright as its kind's floor out of every pool.
    Dim,
}

/// The kinds whose rooms are not night with flames in them, each with
/// exactly how, and the builder whose fault it is. Main's builders show
/// the same. A kind whose fault changes or goes fails here until its row
/// is changed or taken off.
const POOLLESS: &[(Kind, &[Dark], &str)] = &[
    // A church's nave is lit by its coronas (`gothic::church`'s `corona`,
    // hung 3.8 m over its floor, six candles each, every other bay) and its
    // candelabra. Its night must stay dark (`NIGHT`: at most 0.4 of noon's
    // light on its floor), and a corona's pool's heart three times its
    // floor out of every pool: the two cannot both hold. Measured over the
    // seeds of this test, a corona every bay or every other, hung 3.5 m or
    // 4 m, of 6, 12, 24 or 48 candles: the nave is dark only up to 8
    // candles (34-40% of noon), where a corona's heart has 1.0-2.2 times
    // the dark floor; its heart has 3 times from 24 candles on, where the
    // nave has 52-61% of noon. Main's churches show the same: their
    // coronas, hung high, threw no pool.
    (Kind::Cathedral, &[Dark::Dim], "corona: a nave's night"),
    (Kind::Minster, &[Dark::Dim], "corona: a nave's night"),
    (Kind::ParishChurch, &[Dark::Dim], "corona: a nave's night"),
];

/// The measuring behind [`POOLLESS`]'s three rows: for each way of lighting a
/// nave (`gothic::church::NaveLight`: a corona every 1 or 2 bays, hung
/// 3.5 m to 4 m, of 6 to 24 candles; candle stands as half a flame or one),
/// the cathedral's, minster's and parish church's nave's light at
/// midnight as a share of noon's (`NIGHT` allows 40%), and the dimmest
/// and brightest corona's heart, and the dimmest of the other flames',
/// against the floor out of every pool (`POOL` asks 3 times). Run it with
/// `cargo test -p cathedra -- --ignored a_naves_night_against_its_coronas --nocapture`.
#[test]
#[ignore = "a report that prints its table: minutes"]
fn a_naves_night_against_its_coronas() {
    use gothic::church::{NaveLight, Plan};
    const CHURCHES: [Kind; 3] = [Kind::Cathedral, Kind::Minster, Kind::ParishChurch];
    eprintln!(
        "every high candles stand | nave at midnight | corona hearts | other flames' least | both hold"
    );
    for every in [1, 2] {
        for high in [3.5f32, 3.8, 4.0] {
            for candles in [6, 8, 10, 12, 14, 16, 20, 24] {
                for stand in [0.5f32, 1.0] {
                    let lit = NaveLight {
                        every,
                        high,
                        candles,
                        stand,
                    };
                    let build = |kind: Kind, lot: &Lot| {
                        let seed = lot.seed as u32;
                        let mut plan = match kind {
                            Kind::Cathedral => Plan::cathedral(seed),
                            Kind::Minster => Plan::minster(seed),
                            _ => Plan::parish(seed),
                        };
                        plan.nave_light = lit;
                        kinds::raise_church(&plan, lot)
                    };
                    let report = measure_with(2, &CHURCHES, &build);
                    let nave = report
                        .by_room
                        .get(&RoomKind::Nave)
                        .map_or(0.0, |a| a[2].mean() / a[0].mean().max(1e-3));
                    let (mut lo, mut hi, mut rest) = (f32::MAX, 0.0f32, f32::MAX);
                    for k in &report.pools {
                        let far = k.far.mean().max(1e-3);
                        for f in &k.flames {
                            let x = f.heart.mean() / far;
                            if f.high > 2.5 {
                                lo = lo.min(x);
                                hi = hi.max(x);
                            } else {
                                rest = rest.min(x);
                            }
                        }
                    }
                    let both = nave <= NIGHT && lo >= POOL && rest >= POOL;
                    eprintln!(
                        "{every} {high:.1} {candles:>2} {stand:.1} | {:>3.0}% | {lo:.2}x..{hi:.2}x | {rest:.2}x | {}",
                        nave * 100.0,
                        if both { "yes" } else { "no" }
                    );
                }
            }
        }
    }
}

/// The most of the floor indoors that may be unreadable, in hundredths.
const NOON: f32 = 0.5;
const DUSK: f32 = 0.5;
const MIDNIGHT: f32 = 2.0;
/// The most of noon's light a room's floor may have at midnight.
const NIGHT: f32 = 0.4;
/// How many times brighter a flame's pool is than the floor out of every pool, at midnight, at least.
const POOL: f32 = 3.0;
