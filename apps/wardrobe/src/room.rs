//! The yard: a walled court of flagstones twelve metres square with a
//! chequered plinth in its middle, and six things to try what is held on:
//! a log, an ore rock, a soil patch, a locked chest, a training dummy and
//! a dark alcove. This file is the yard's shape (its mesh, where one can
//! walk, what is looked at) and what using a thing on each of them does.

use crate::render::Vertex;
use crate::folk::{ActionKind, CraftedTool, Ramp, ToolKind};
use glam::{Mat4, Quat, Vec2, Vec3};

/// Half the court's side, and its walls' height.
pub const HALF: f32 = 6.0;
const WALL: f32 = 3.6;
/// The plinth's top, where the figure stands.
pub const PLINTH: Vec3 = Vec3::new(0.0, 0.3, 0.0);
/// How far a held thing reaches.
pub const REACH: f32 = 2.6;
/// A walker's radius.
const BODY: f32 = 0.3;
/// The alcove: a recess in the west wall, this deep, half this wide, this high.
const ALCOVE: (f32, f32, f32) = (2.4, 1.3, 2.5);
/// Where the brazier stands.
pub const BRAZIER: Vec3 = Vec3::new(2.8, 0.0, 1.6);

const LOG: Vec3 = Vec3::new(-4.2, 0.0, -4.2);
const ORE: Vec3 = Vec3::new(4.2, 0.0, -4.2);
const SOIL: Vec3 = Vec3::new(-4.1, 0.0, 4.1);
const CHEST: Vec3 = Vec3::new(4.2, 0.0, 4.2);
const DUMMY: Vec3 = Vec3::new(0.0, 0.0, -5.0);

/// How much work each thing takes.
pub const CHOPS: u8 = 4;
pub const BLOWS: u8 = 4;
pub const ROWS_TILLED: u8 = 4;
pub const PINS: u8 = 3;

/// The patterns the shader knows, by number.
mod pattern {
    pub const FLAT: f32 = 0.0;
    pub const ASHLAR: f32 = 1.0;
    pub const FLAGS: f32 = 2.0;
    pub const PLANKS: f32 = 3.0;
    pub const EARTH: f32 = 4.0;
    pub const TILLED: f32 = 5.0;
    pub const ORE: f32 = 6.0;
    pub const STREAKS: f32 = 7.0;
    pub const CHEQUER: f32 = 8.0;
    pub const GILT: f32 = 9.0;
}

/// How a face is drawn.
#[derive(Clone, Copy, Debug)]
struct Paint {
    ramp: Ramp,
    shade: f32,
    pattern: f32,
    second: Ramp,
    glow: f32,
    /// How much of the sky the face sees.
    sky: f32,
}

impl Paint {
    const fn new(ramp: Ramp, shade: f32, pattern: f32) -> Paint {
        Paint {
            ramp,
            shade,
            pattern,
            second: Ramp::Stone,
            glow: 0.0,
            sky: 1.0,
        }
    }

    const fn second(mut self, ramp: Ramp) -> Paint {
        self.second = ramp;
        self
    }

    const fn glow(mut self, glow: f32) -> Paint {
        self.glow = glow;
        self
    }

    const fn sky(mut self, sky: f32) -> Paint {
        self.sky = sky;
        self
    }
}

const STONE_WALL: Paint = Paint::new(Ramp::Lime, 4.0, pattern::ASHLAR);
const FLOOR: Paint = Paint::new(Ramp::Lime, 3.0, pattern::FLAGS);
const TIMBER: Paint = Paint::new(Ramp::Wood, 4.0, pattern::PLANKS);
const BARK: Paint = Paint::new(Ramp::Wood, 2.0, pattern::STREAKS);
const IRON: Paint = Paint::new(Ramp::Stone, 3.0, pattern::FLAT);
const GOLD: Paint = Paint::new(Ramp::Gold, 5.0, pattern::FLAT);
const FLAME: Paint = Paint::new(Ramp::Gold, 6.0, pattern::FLAT).glow(1.0);

/// A mesh being built.
#[derive(Default)]
struct Mesh {
    vertices: Vec<Vertex>,
}

impl Mesh {
    /// A flat face with corners `c` in order round it, looking along `normal`.
    fn quad(&mut self, c: [Vec3; 4], normal: Vec3, paint: Paint) {
        let [a, b, c, d] = c;
        for at in [a, b, c, a, c, d] {
            self.vertices.push(Vertex {
                at: [at.x, at.y, at.z, paint.sky],
                facing: [normal.x, normal.y, normal.z, paint.pattern],
                paint: [
                    f32::from(paint.ramp.index()),
                    paint.shade,
                    paint.glow,
                    f32::from(paint.second.index()),
                ],
            });
        }
    }

    /// A box `half` a side about its middle, placed by `to`.
    fn block_at(&mut self, to: Mat4, half: Vec3, paint: Paint) {
        let faces = [
            (Vec3::X, Vec3::Y, Vec3::Z),
            (Vec3::NEG_X, Vec3::Y, Vec3::NEG_Z),
            (Vec3::Y, Vec3::Z, Vec3::X),
            (Vec3::NEG_Y, Vec3::X, Vec3::Z),
            (Vec3::Z, Vec3::X, Vec3::Y),
            (Vec3::NEG_Z, Vec3::Y, Vec3::X),
        ];
        for (n, u, v) in faces {
            let corner = |su: f32, sv: f32| to.transform_point3((n + u * su + v * sv) * half);
            let corners = [
                corner(-1.0, -1.0),
                corner(1.0, -1.0),
                corner(1.0, 1.0),
                corner(-1.0, 1.0),
            ];
            self.quad(corners, to.transform_vector3(n).normalize_or(n), paint);
        }
    }

    /// An upright eight-sided post standing on `base`: a log.
    fn post(&mut self, base: Vec3, radius: f32, height: f32, side: Paint, top: Paint) {
        let around = |k: f32, y: f32| {
            let turn = k / 8.0 * std::f32::consts::TAU;
            base + Vec3::new(turn.cos() * radius, y, turn.sin() * radius)
        };
        let middle = base + Vec3::Y * height;
        for k in 0..8 {
            let (a, b) = (k as f32 + 0.5, k as f32 + 1.5);
            let out = (around(k as f32 + 1.0, 0.0) - base).normalize_or(Vec3::X);
            let face = [
                around(a, 0.0),
                around(b, 0.0),
                around(b, height),
                around(a, height),
            ];
            self.quad(face, out, side);
            // A wedge of the top: a face with two corners in one place.
            let wedge = [
                middle,
                around(a, height),
                around(b, height),
                around(b, height),
            ];
            self.quad(wedge, Vec3::Y, top);
        }
    }

    /// A box from `min` to `max`.
    fn block(&mut self, min: Vec3, max: Vec3, paint: Paint) {
        let to = Mat4::from_translation((min + max) / 2.0);
        self.block_at(to, (max - min) / 2.0, paint);
    }

    /// An upright wall face from `a` to `b` along the ground, `from..to`
    /// high, looking along `normal`.
    fn wall(&mut self, a: Vec2, b: Vec2, (from, to): (f32, f32), normal: Vec3, paint: Paint) {
        let at = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
        self.quad(
            [at(a, from), at(b, from), at(b, to), at(a, to)],
            normal,
            paint,
        );
    }
}

/// One of the things to try a tool on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    Log,
    Ore,
    Soil,
    Chest,
    Dummy,
    Alcove,
}

impl Target {
    pub const ALL: [Target; 6] = [
        Target::Log,
        Target::Ore,
        Target::Soil,
        Target::Chest,
        Target::Dummy,
        Target::Alcove,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Target::Log => "timber log",
            Target::Ore => "ore rock",
            Target::Soil => "soil patch",
            Target::Chest => "locked chest",
            Target::Dummy => "training dummy",
            Target::Alcove => "dark alcove",
        }
    }

    /// The box a look must cross to be at it.
    fn bounds(self) -> (Vec3, Vec3) {
        let about = |at: Vec3, half: f32, high: f32| {
            (
                at - Vec3::new(half, 0.0, half),
                at + Vec3::new(half, high, half),
            )
        };
        match self {
            Target::Log => about(LOG, 0.45, 1.0),
            Target::Ore => about(ORE, 0.7, 1.1),
            Target::Soil => about(SOIL, 1.1, 0.12),
            Target::Chest => about(CHEST, 0.55, 0.8),
            Target::Dummy => about(DUMMY, 0.6, 1.9),
            Target::Alcove => (
                Vec3::new(-HALF - ALCOVE.0, 0.0, -ALCOVE.1),
                Vec3::new(-HALF, ALCOVE.2, ALCOVE.1),
            ),
        }
    }

    /// Where to stand to try it, and the way to look from there.
    pub fn stand(self) -> (Vec3, Vec3) {
        let (min, max) = self.bounds();
        let middle = (min + max) / 2.0;
        let level = Vec3::new(middle.x, 0.0, middle.z);
        // A step back toward the court's middle (the alcove: at its mouth).
        let back = match self {
            Target::Alcove => Vec3::new(-HALF + 1.2, 0.0, 0.0),
            _ => level - level.normalize_or(Vec3::Z) * 1.7,
        };
        let eye = back + Vec3::Y * EYE;
        (
            back,
            (middle.min(Vec3::new(9.0, 1.2, 9.0)) - eye).normalize_or(Vec3::NEG_Z),
        )
    }
}

/// A walker's eye above the ground.
pub const EYE: f32 = 1.6;

/// The yard and what has been done in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Room {
    /// Blows landed on each thing, up to what it takes.
    pub chopped: u8,
    pub mined: u8,
    pub tilled: u8,
    pub picked: u8,
    /// Blows the dummy has taken, and the last one's strength.
    pub hits: u32,
    pub last_blow: f32,
    /// A light is being held to the alcove.
    pub alcove_lit: bool,
    /// Seconds left of what a blow sets off: the dummy's rocking, sparks
    /// off the rock, chips off the log.
    rocking: f32,
    sparks: f32,
    chips: f32,
}

/// Where a ray from `from` along `dir` enters the box `min..max`, as a
/// distance along it; `None` when it misses.
fn enters(from: Vec3, dir: Vec3, (min, max): (Vec3, Vec3)) -> Option<f32> {
    let (mut near, mut far) = (0.0f32, f32::INFINITY);
    let rays = from.to_array().into_iter().zip(dir.to_array());
    let sides = min.to_array().into_iter().zip(max.to_array());
    for ((o, d), (lo, hi)) in rays.zip(sides) {
        if d.abs() < 1e-6 {
            if o < lo || o > hi {
                return None;
            }
            continue;
        }
        let (a, b) = ((lo - o) / d, (hi - o) / d);
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    (near <= far).then_some(near)
}

impl Room {
    /// What an eye at `eye` looking along `forward` has in reach: the
    /// nearest thing its look crosses within [`REACH`].
    pub fn target(&self, eye: Vec3, forward: Vec3) -> Option<Target> {
        let dir = forward.normalize_or(Vec3::NEG_Z);
        let hit = |t: Target| Some((enters(eye, dir, t.bounds())?, t));
        let near = Target::ALL.into_iter().filter_map(hit);
        near.filter(|(far, _)| *far <= REACH)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, target)| target)
    }

    /// `tool` used on `target`: what happens, in words. The right thing
    /// for the job moves it on; anything else says what would.
    pub fn strike(&mut self, target: Option<Target>, tool: Option<&CraftedTool>) -> String {
        let Some(tool) = tool else {
            return match target {
                Some(t) => format!("Bare hands do nothing to the {}.", t.name()),
                None => "Your hands are empty.".into(),
            };
        };
        let (kind, action, name) = (tool.kind(), tool.kind().action(), tool.display_name());
        let Some(target) = target else {
            return format!("The {name} meets only air.");
        };
        // One more of `most`, when there is more to do.
        let more = |done: &mut u8, most: u8| {
            let news = *done < most;
            *done = (*done + 1).min(most);
            news
        };
        match target {
            Target::Log if action == ActionKind::Chop => {
                if !more(&mut self.chopped, CHOPS) {
                    return "The log is firewood already.".into();
                }
                self.chips = 0.5;
                match self.chopped {
                    CHOPS => format!("The {name} splits the log into firewood."),
                    n => format!("Chips fly: the {name} bites the log ({n}/{CHOPS})."),
                }
            }
            Target::Log => format!(
                "A {} will not fell timber: chop it with an axe.",
                kind.name()
            ),
            Target::Ore if kind == ToolKind::Pickaxe => {
                if !more(&mut self.mined, BLOWS) {
                    return "The rock is mined out.".into();
                }
                self.sparks = 0.45;
                match self.mined {
                    BLOWS => format!("The {name} breaks the last of the ore free."),
                    n => format!("Sparks fly: the {name} cracks the ore rock ({n}/{BLOWS})."),
                }
            }
            Target::Ore if action.strikes() || action == ActionKind::Till => {
                self.sparks = 0.25;
                format!("The {name} rings off the rock: it wants a pickaxe.")
            }
            Target::Ore => format!("A {} will not break rock: bring a pickaxe.", kind.name()),
            Target::Soil if action == ActionKind::Till => {
                if !more(&mut self.tilled, ROWS_TILLED) {
                    return "The patch is tilled from end to end.".into();
                }
                format!(
                    "The {name} turns the soil dark ({}/{ROWS_TILLED} rows).",
                    self.tilled
                )
            }
            Target::Soil => format!("A {} will not till: use a hoe or a shovel.", kind.name()),
            Target::Chest if action == ActionKind::PickLock => {
                if !more(&mut self.picked, PINS) {
                    return "The chest stands open.".into();
                }
                match self.picked {
                    PINS => format!("The last pin sets: the {name} opens the chest."),
                    n => format!("A pin sets under the {name} ({n}/{PINS})."),
                }
            }
            Target::Chest if self.picked >= PINS => "The chest stands open.".into(),
            Target::Chest => format!("A {} will not open a lock: pick it.", kind.name()),
            Target::Dummy if action.strikes() => {
                self.hits += 1;
                self.last_blow = tool.damage();
                self.rocking = 0.6;
                format!(
                    "The {name} strikes the dummy for {:.1} (blow {}).",
                    self.last_blow, self.hits
                )
            }
            Target::Dummy if action == ActionKind::Block => {
                format!("You square up to the dummy behind the {name}.")
            }
            Target::Dummy => format!("A {} is no weapon: the dummy stands.", kind.name()),
            Target::Alcove if kind.emits_light().is_some() => {
                self.alcove_lit = true;
                format!("The {name} lights the alcove: a gilt relief shows.")
            }
            Target::Alcove => format!("A {} gives no light: the alcove stays dark.", kind.name()),
        }
    }

    /// Time passes: what blows set off dies down. `light_near` is whether
    /// a light is carried at the alcove's mouth.
    pub fn tick(&mut self, dt: f32, light_near: bool) {
        for timer in [&mut self.rocking, &mut self.sparks, &mut self.chips] {
            *timer = (*timer - dt).max(0.0);
        }
        self.alcove_lit = light_near;
    }

    /// Whether a point is inside the alcove.
    pub fn in_alcove(at: Vec3) -> bool {
        at.x < -HALF
    }

    /// Whether a light carried at `at` reaches into the alcove.
    pub fn lights_alcove(at: Vec3) -> bool {
        at.x < -HALF + 3.0 && at.z.abs() < ALCOVE.1 + 1.5
    }

    /// How much of the sky a point sees: none under the alcove's roof.
    pub fn sky_at(at: Vec3) -> f32 {
        if Room::in_alcove(at) { 0.0 } else { 1.0 }
    }

    /// The solid things on the floor, as boxes on the ground plan.
    fn solids(&self) -> [(Vec2, Vec2); 6] {
        let about = |at: Vec3, half: f32| {
            let c = Vec2::new(at.x, at.z);
            (c - half, c + half)
        };
        [
            about(PLINTH, 1.1),
            about(LOG, 0.4),
            about(ORE, 0.65),
            about(CHEST, 0.5),
            about(DUMMY, 0.35),
            about(BRAZIER, 0.25),
        ]
    }

    /// Where a walker going from `from` to `to` ends up: inside the walls
    /// (or the alcove) and outside everything solid.
    pub fn walk(&self, from: Vec3, to: Vec3) -> Vec3 {
        let to = if to.is_finite() { to } else { from };
        let edge = HALF - BODY;
        let mut at = Vec2::new(to.x, to.z);
        // The alcove's mouth lets a walker through the west wall, and its
        // sides keep one who is in it from going anywhere but out.
        let mouth = ALCOVE.1 - BODY;
        if from.x < -edge {
            at.y = at.y.clamp(-mouth, mouth);
        }
        let west = if at.y.abs() <= mouth {
            -HALF - ALCOVE.0 + BODY
        } else {
            -edge
        };
        at.x = at.x.clamp(west, edge);
        at.y = at.y.clamp(-edge, edge);
        for (min, max) in self.solids() {
            let (min, max) = (min - BODY, max + BODY);
            if at.x <= min.x || at.x >= max.x || at.y <= min.y || at.y >= max.y {
                continue;
            }
            // Out by the nearest side.
            let sides = [
                (at.x - min.x, Vec2::new(min.x, at.y)),
                (max.x - at.x, Vec2::new(max.x, at.y)),
                (at.y - min.y, Vec2::new(at.x, min.y)),
                (max.y - at.y, Vec2::new(at.x, max.y)),
            ];
            if let Some((_, out)) = sides.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)) {
                at = out;
            }
        }
        Vec3::new(at.x, from.y, at.y)
    }

    /// What has been done, on one line.
    pub fn status(&self) -> String {
        format!(
            "log={}/{CHOPS} ore={}/{BLOWS} soil={}/{ROWS_TILLED} chest={}/{PINS} dummy={} alcove={}",
            self.chopped,
            self.mined,
            self.tilled,
            self.picked,
            self.hits,
            if self.alcove_lit { "lit" } else { "dark" }
        )
    }

    /// The yard as it stands, as triangles. `flame` is whether the brazier
    /// burns, and `wisp` where a loose light floats, if one does.
    pub fn mesh(&self, flame: bool, wisp: Option<Vec3>) -> Vec<Vertex> {
        let mut m = Mesh::default();
        self.court(&mut m);
        self.alcove(&mut m);
        self.log(&mut m);
        self.ore(&mut m);
        self.soil(&mut m);
        self.chest(&mut m);
        self.dummy(&mut m);
        // The brazier: a post, a bowl, and its fire when it burns.
        let b = BRAZIER;
        m.block(
            b + Vec3::new(-0.06, 0.0, -0.06),
            b + Vec3::new(0.06, 1.0, 0.06),
            IRON,
        );
        m.block(
            b + Vec3::new(-0.22, 1.0, -0.22),
            b + Vec3::new(0.22, 1.14, 0.22),
            IRON,
        );
        if flame {
            m.block(
                b + Vec3::new(-0.14, 1.14, -0.14),
                b + Vec3::new(0.14, 1.4, 0.14),
                FLAME,
            );
            m.block(
                b + Vec3::new(-0.07, 1.4, -0.07),
                b + Vec3::new(0.07, 1.6, 0.07),
                FLAME,
            );
        }
        if let Some(at) = wisp {
            m.block(at - Vec3::splat(0.08), at + Vec3::splat(0.08), FLAME);
        }
        m.vertices
    }

    fn court(&self, m: &mut Mesh) {
        let h = HALF;
        let floor = [
            Vec3::new(-h, 0.0, -h),
            Vec3::new(-h, 0.0, h),
            Vec3::new(h, 0.0, h),
            Vec3::new(h, 0.0, -h),
        ];
        m.quad(floor, Vec3::Y, FLOOR);
        let high = (0.0, WALL);
        m.wall(
            Vec2::new(-h, -h),
            Vec2::new(h, -h),
            high,
            Vec3::Z,
            STONE_WALL,
        );
        m.wall(
            Vec2::new(h, h),
            Vec2::new(-h, h),
            high,
            Vec3::NEG_Z,
            STONE_WALL,
        );
        m.wall(
            Vec2::new(h, -h),
            Vec2::new(h, h),
            high,
            Vec3::NEG_X,
            STONE_WALL,
        );
        // The west wall, round the alcove's mouth.
        let (_, wide, tall) = ALCOVE;
        m.wall(
            Vec2::new(-h, h),
            Vec2::new(-h, wide),
            high,
            Vec3::X,
            STONE_WALL,
        );
        m.wall(
            Vec2::new(-h, -wide),
            Vec2::new(-h, -h),
            high,
            Vec3::X,
            STONE_WALL,
        );
        m.wall(
            Vec2::new(-h, wide),
            Vec2::new(-h, -wide),
            (tall, WALL),
            Vec3::X,
            STONE_WALL,
        );
        // The plinth: a chequer of pale and dark stone.
        let chequer = Paint::new(Ramp::Lime, 6.0, pattern::CHEQUER);
        m.block(
            Vec3::new(-1.1, 0.0, -1.1),
            Vec3::new(1.1, PLINTH.y, 1.1),
            chequer,
        );
    }

    fn alcove(&self, m: &mut Mesh) {
        let (deep, wide, tall) = ALCOVE;
        let (front, back) = (-HALF, -HALF - deep);
        let dark = STONE_WALL.sky(0.0);
        let corner = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        let floor = [
            corner(back, 0.0, -wide),
            corner(back, 0.0, wide),
            corner(front, 0.0, wide),
            corner(front, 0.0, -wide),
        ];
        m.quad(floor, Vec3::Y, FLOOR.sky(0.0));
        m.quad(floor.map(|c| c + Vec3::Y * tall), Vec3::NEG_Y, dark);
        m.wall(
            Vec2::new(back, wide),
            Vec2::new(back, -wide),
            (0.0, tall),
            Vec3::X,
            dark,
        );
        m.wall(
            Vec2::new(back, -wide),
            Vec2::new(front, -wide),
            (0.0, tall),
            Vec3::Z,
            dark,
        );
        m.wall(
            Vec2::new(front, wide),
            Vec2::new(back, wide),
            (0.0, tall),
            Vec3::NEG_Z,
            dark,
        );
        // What a light finds there: a gilt relief over a stone table.
        let gilt = Paint::new(Ramp::Gold, 3.0, pattern::GILT).sky(0.0);
        let x = back + 0.03;
        let relief = [
            corner(x, 0.9, 0.8),
            corner(x, 0.9, -0.8),
            corner(x, 2.1, -0.8),
            corner(x, 2.1, 0.8),
        ];
        m.quad(relief, Vec3::X, gilt);
        m.block(corner(back, 0.0, -0.6), corner(back + 0.5, 0.75, 0.6), dark);
    }

    fn log(&self, m: &mut Mesh) {
        let left = f32::from(CHOPS - self.chopped.min(CHOPS)) / f32::from(CHOPS);
        // The log wears down to a stump as it is chopped.
        let high = 0.25 + 0.7 * left;
        let rings = Paint::new(Ramp::Wood, 6.0, pattern::EARTH);
        m.post(LOG, 0.3, high, BARK, rings);
        // What has been cut lies about it; chips still in the air fly out.
        let pale = Paint::new(Ramp::Wood, 6.0, pattern::FLAT);
        for k in 0..u32::from(self.chopped) * 3 {
            let turn = k as f32 * 2.4;
            let out = 0.55 + (k % 3) as f32 * 0.22;
            let at = LOG + Vec3::new(turn.cos() * out, 0.04, turn.sin() * out);
            let to = Mat4::from_rotation_translation(Quat::from_rotation_y(turn * 1.7), at);
            m.block_at(to, Vec3::new(0.11, 0.04, 0.05), pale);
        }
        if self.chopped >= CHOPS {
            for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
                let at = LOG + Vec3::new(side * 0.75, 0.13, 0.45 - k as f32 * 0.3);
                let to = Mat4::from_rotation_translation(Quat::from_rotation_y(side * 0.5), at);
                m.block_at(to, Vec3::new(0.4, 0.13, 0.13), BARK);
            }
        }
        let flying = self.chips / 0.5;
        if flying > 0.0 {
            for k in 0..5 {
                let turn = k as f32 * 1.3 + 0.4;
                let out = (1.0 - flying) * 0.9 + 0.2;
                let up = high + flying * (1.0 - flying) * 2.4;
                let at = LOG + Vec3::new(turn.cos() * out, up, turn.sin() * out);
                m.block(at - Vec3::splat(0.035), at + Vec3::splat(0.035), pale);
            }
        }
    }

    fn ore(&self, m: &mut Mesh) {
        let left = f32::from(BLOWS - self.mined.min(BLOWS)) / f32::from(BLOWS);
        let rock = Paint::new(Ramp::Stone, 3.0, pattern::ORE).second(Ramp::Gold);
        let lumps = [
            (Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.5, 0.45, 0.42), 0.35),
            (Vec3::new(0.42, 0.0, 0.2), Vec3::new(0.3, 0.28, 0.3), -0.5),
            (
                Vec3::new(-0.38, 0.0, -0.22),
                Vec3::new(0.28, 0.33, 0.26),
                0.9,
            ),
        ];
        for (offset, half, turn) in lumps {
            // The rock breaks down as it is mined; a stub of it stays.
            let half = half * (0.35 + 0.65 * left);
            let at = ORE + offset + Vec3::Y * half.y;
            let to = Mat4::from_rotation_translation(Quat::from_rotation_y(turn), at);
            m.block_at(to, half, rock);
        }
        // The ore won lies in front of it.
        for k in 0..u32::from(self.mined) {
            let at = ORE + Vec3::new(-0.9 + k as f32 * 0.22, 0.07, 0.85 - k as f32 * 0.1);
            let to = Mat4::from_rotation_translation(Quat::from_rotation_y(k as f32), at);
            m.block_at(to, Vec3::splat(0.07), GOLD.glow(0.15));
        }
        let flying = self.sparks / 0.45;
        if flying > 0.0 {
            for k in 0..7 {
                let turn = k as f32 * 0.9;
                let out = (1.0 - flying) * 0.8 + 0.3;
                let at = ORE
                    + Vec3::new(
                        turn.cos() * out,
                        0.6 + (turn * 2.0).sin() * 0.3 + flying * 0.3,
                        turn.sin() * out,
                    );
                m.block(at - Vec3::splat(0.025), at + Vec3::splat(0.025), FLAME);
            }
        }
    }

    fn soil(&self, m: &mut Mesh) {
        let earth = Paint::new(Ramp::Wood, 4.0, pattern::EARTH);
        let turned = Paint::new(Ramp::Wood, 2.0, pattern::TILLED);
        let (half, rows) = (1.1, f32::from(ROWS_TILLED));
        for row in 0..ROWS_TILLED {
            let done = row < self.tilled;
            let z0 = SOIL.z - half + f32::from(row) * 2.0 * half / rows;
            let z1 = z0 + 2.0 * half / rows;
            // A tilled row stands a little proud of the rest.
            let high = if done { 0.07 } else { 0.03 };
            m.block(
                Vec3::new(SOIL.x - half, 0.0, z0),
                Vec3::new(SOIL.x + half, high, z1),
                if done { turned } else { earth },
            );
        }
    }

    fn chest(&self, m: &mut Mesh) {
        let open = self.picked >= PINS;
        let (w, d) = (0.45, 0.3);
        m.block(
            CHEST - Vec3::new(w, 0.0, d),
            CHEST + Vec3::new(w, 0.42, d),
            TIMBER,
        );
        for x in [-0.3, 0.3] {
            let band = CHEST + Vec3::X * x;
            m.block(
                band - Vec3::new(0.04, 0.0, d + 0.01),
                band + Vec3::new(0.04, 0.43, d + 0.01),
                IRON,
            );
        }
        // The lid, hinged along the back; thrown back when the lock gives.
        let hinge = CHEST + Vec3::new(0.0, 0.42, d);
        let lift = if open { -1.9 } else { 0.0 };
        let lid = Mat4::from_translation(hinge)
            * Mat4::from_rotation_x(lift)
            * Mat4::from_translation(Vec3::new(0.0, 0.08, -d));
        m.block_at(lid, Vec3::new(w, 0.08, d), TIMBER);
        // The lock: a plate with a light for each pin set.
        let plate = CHEST + Vec3::new(0.0, 0.3, -d - 0.02);
        m.block(
            plate - Vec3::new(0.08, 0.08, 0.01),
            plate + Vec3::new(0.08, 0.08, 0.01),
            IRON,
        );
        for pin in 0..self.picked.min(PINS) {
            let at = plate + Vec3::new(-0.05 + f32::from(pin) * 0.05, 0.0, -0.015);
            m.block(
                at - Vec3::splat(0.018),
                at + Vec3::splat(0.018),
                GOLD.glow(0.6),
            );
        }
        if open {
            let hoard = CHEST + Vec3::Y * 0.4;
            m.block(
                hoard - Vec3::new(w - 0.06, 0.03, d - 0.06),
                hoard + Vec3::new(w - 0.06, 0.06, d - 0.06),
                GOLD.glow(0.5),
            );
        }
    }

    fn dummy(&self, m: &mut Mesh) {
        // Struck, it rocks on its foot and comes to rest.
        let lean = (self.rocking * 22.0).sin() * 0.35 * (self.rocking / 0.6);
        let stand = Mat4::from_translation(DUMMY) * Mat4::from_rotation_x(lean);
        let straw = Paint::new(Ramp::Gold, 4.0, pattern::STREAKS).second(Ramp::Wood);
        let sack = Paint::new(Ramp::Lime, 5.0, pattern::EARTH);
        let mut part = |at: Vec3, half: Vec3, paint: Paint| {
            m.block_at(stand * Mat4::from_translation(at), half, paint);
        };
        part(
            Vec3::new(0.0, 0.75, 0.0),
            Vec3::new(0.06, 0.75, 0.06),
            TIMBER,
        );
        part(
            Vec3::new(0.0, 1.3, 0.0),
            Vec3::new(0.55, 0.05, 0.05),
            TIMBER,
        );
        part(
            Vec3::new(0.0, 1.05, 0.0),
            Vec3::new(0.27, 0.33, 0.17),
            straw,
        );
        part(Vec3::new(0.0, 1.62, 0.0), Vec3::new(0.15, 0.16, 0.15), sack);
        m.block(
            DUMMY - Vec3::new(0.3, 0.0, 0.3),
            DUMMY + Vec3::new(0.3, 0.08, 0.3),
            TIMBER,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folk::{Item, ItemKind};

    fn tool(kind: ToolKind) -> CraftedTool {
        match ItemKind::Tool(kind).plain() {
            Ok(Item::Tool(tool)) => tool,
            other => panic!("{kind:?} made {other:?}"),
        }
    }

    /// The thing each kind of tool is for, if any.
    fn made_for(kind: ToolKind) -> Vec<Target> {
        let action = kind.action();
        let mut out = Vec::new();
        if action == ActionKind::Chop {
            out.push(Target::Log);
        }
        if kind == ToolKind::Pickaxe {
            out.push(Target::Ore);
        }
        if action == ActionKind::Till {
            out.push(Target::Soil);
        }
        if action == ActionKind::PickLock {
            out.push(Target::Chest);
        }
        if action.strikes() {
            out.push(Target::Dummy);
        }
        if kind.emits_light().is_some() {
            out.push(Target::Alcove);
        }
        out
    }

    #[test]
    fn each_thing_yields_to_the_right_tool_and_to_no_other() {
        for kind in ToolKind::ALL {
            for target in Target::ALL {
                let mut room = Room::default();
                let said = room.strike(Some(target), Some(&tool(kind)));
                assert!(!said.is_empty());
                let changed = Room {
                    sparks: 0.0,
                    ..room.clone()
                } != Room::default();
                let right = made_for(kind).contains(&target);
                assert_eq!(
                    changed,
                    right,
                    "{} on the {}: {said}",
                    kind.name(),
                    target.name()
                );
            }
            // Everything is for something.
            assert!(
                !made_for(kind).is_empty() || kind.action() == ActionKind::Block,
                "{}",
                kind.name()
            );
        }
    }

    #[test]
    fn work_is_counted_and_ends() {
        let mut room = Room::default();
        let axe = tool(ToolKind::WoodAxe);
        for n in 1..=CHOPS + 3 {
            room.strike(Some(Target::Log), Some(&axe));
            assert_eq!(room.chopped, n.min(CHOPS));
        }
        let pick = tool(ToolKind::Lockpick);
        for n in 1..=PINS + 2 {
            room.strike(Some(Target::Chest), Some(&pick));
            assert_eq!(room.picked, n.min(PINS));
        }
        for _ in 0..9 {
            room.strike(Some(Target::Ore), Some(&tool(ToolKind::Pickaxe)));
            room.strike(Some(Target::Soil), Some(&tool(ToolKind::Hoe)));
            room.strike(Some(Target::Dummy), Some(&tool(ToolKind::Mace)));
        }
        assert_eq!(
            (room.mined, room.tilled, room.hits),
            (BLOWS, ROWS_TILLED, 9)
        );
        assert!(room.last_blow > 0.0);
        assert!(room.status().contains("log=4/4") && room.status().contains("chest=3/3"));
        // Nothing in hand, or nothing in reach, changes nothing.
        let before = room.clone();
        room.strike(Some(Target::Dummy), None);
        room.strike(None, Some(&axe));
        room.strike(None, None);
        assert_eq!(room, before);
    }

    #[test]
    fn what_is_stood_before_is_what_is_in_reach() {
        let room = Room::default();
        for target in Target::ALL {
            let (feet, look) = target.stand();
            let eye = feet + Vec3::Y * EYE;
            assert_eq!(room.target(eye, look), Some(target), "{}", target.name());
            assert_eq!(
                room.walk(feet, feet),
                feet,
                "{}: one can stand there",
                target.name()
            );
            // Turned about, or from the far side of the court, it is not.
            assert_eq!(room.target(eye, Vec3::Y), None);
            assert_ne!(room.target(eye, -look), Some(target));
        }
        assert_eq!(room.target(Vec3::new(0.0, EYE, 3.0), Vec3::NEG_Z), None);
    }

    #[test]
    fn a_walker_stays_in_the_yard_and_out_of_what_is_solid() {
        let room = Room::default();
        let mut at = Vec3::new(0.0, 0.0, 3.5);
        let mut state = 0x9e37_79b9_u32;
        let mut reached_alcove = false;
        for step in 0..40_000 {
            // A walk that turns now and then, by a rule (no generator here).
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let turn = (state >> 8) as f32 / 16_777_216.0 * std::f32::consts::TAU;
            let stride = if step % 50 < 25 {
                Vec3::new(turn.cos(), 0.0, turn.sin())
            } else {
                Vec3::new(-1.0, 0.0, -at.z.signum() * 0.3)
            };
            at = room.walk(at, at + stride * 0.11);
            assert!(at.is_finite() && at.y == 0.0);
            assert!(
                at.x.abs() <= HALF + ALCOVE.0 && at.z.abs() <= HALF,
                "{at} is outside"
            );
            if at.x < -HALF + BODY {
                assert!(at.z.abs() <= ALCOVE.1, "{at} is in the wall");
                reached_alcove |= Room::in_alcove(at);
            }
            for (min, max) in room.solids() {
                let inside = at.x > min.x && at.x < max.x && at.z > min.y && at.z < max.y;
                assert!(!inside, "{at} is inside something solid");
            }
        }
        assert!(reached_alcove, "the alcove can be walked into");
        assert_eq!(room.walk(at, Vec3::NAN), at);
        assert_eq!(Room::sky_at(Vec3::new(-7.0, 1.0, 0.0)), 0.0);
        assert_eq!(Room::sky_at(Vec3::ZERO), 1.0);
    }

    #[test]
    fn the_mesh_is_whole_triangles_with_unit_normals_and_changes_with_the_work() {
        let mut room = Room::default();
        let fresh = room.mesh(false, None);
        for mesh in [&fresh, &room.mesh(true, Some(Vec3::Y))] {
            assert!(mesh.len() > 300 && mesh.len() % 3 == 0);
            for v in mesh.iter() {
                let [x, y, z, pattern] = v.facing;
                assert!(((x * x + y * y + z * z).sqrt() - 1.0).abs() < 1e-3);
                assert!(v.at.iter().chain(&v.paint).all(|f| f.is_finite()));
                assert!((0.0..=9.0).contains(&pattern) && pattern.fract() == 0.0);
                assert!((0.0..8.0).contains(&v.paint[0]) && (0.0..8.0).contains(&v.paint[3]));
            }
        }
        assert_eq!(fresh, room.mesh(false, None), "the same yard twice");
        assert!(
            room.mesh(true, None).len() > fresh.len(),
            "a burning brazier has a flame"
        );
        let jobs = [
            (Target::Log, ToolKind::WoodAxe),
            (Target::Ore, ToolKind::Pickaxe),
            (Target::Soil, ToolKind::Hoe),
            (Target::Chest, ToolKind::Lockpick),
            (Target::Dummy, ToolKind::Mace),
        ];
        for (target, kind) in jobs {
            let before = room.mesh(false, None);
            for _ in 0..4 {
                room.strike(Some(target), Some(&tool(kind)));
            }
            assert_ne!(
                room.mesh(false, None),
                before,
                "{} looks as it did",
                target.name()
            );
        }
        // What a blow sets flying comes to rest.
        let flying = room.mesh(false, None);
        room.tick(5.0, false);
        let settled = room.mesh(false, None);
        assert_ne!(flying, settled);
        room.tick(5.0, false);
        assert_eq!(room.mesh(false, None), settled);
    }
}
