//! The land and who is in it, one turn at a time. The same seed and the
//! same moves give the same world; `now` (seconds) only dates what
//! happened, for the drawing.

use crate::lexicon::{BITE, CLAW, Ground, IRON_SWORD, PARTS, SLASH, STAB, Thing, Who};
use crate::say::{self, Line};
use seed::{Fractal, Noise, Rng, cell, unit};
use std::collections::VecDeque;

pub const WIDE: i32 = 84;
pub const HIGH: i32 = 46;
/// The road from the village over the river to the temple.
pub const ROAD: i32 = 23;
pub const START: Pos = (16, 18);
pub const TEMPLE: Pos = (66, 21);

pub type Pos = (i32, i32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    pub ground: Ground,
    pub thing: Option<Thing>,
    /// Which house it is in (its roof is off while I am inside).
    pub house: Option<u8>,
    pub blood: bool,
}

impl Tile {
    pub fn blocks(&self) -> bool {
        self.ground.blocks() || self.thing.is_some_and(Thing::blocks)
    }
}

#[derive(Clone, Debug)]
pub struct Actor {
    pub who: Who,
    pub at: Pos,
    pub from: Pos,
    /// When it last moved, struck and was hurt.
    pub moved: f32,
    pub struck: Option<(f32, Pos)>,
    pub hurt: f32,
    pub life: i32,
}

/// A number that rises from a blow.
#[derive(Clone, Copy, Debug)]
pub struct Pop {
    pub at: Pos,
    pub when: f32,
    pub harm: u32,
    pub mine: bool,
}

pub struct World {
    pub seed: u64,
    tiles: Vec<Tile>,
    /// Lamplight on each tile, 0..1, walls in its way.
    lamp: Vec<f32>,
    /// `actors[0]` is me.
    pub actors: Vec<Actor>,
    pub log: Vec<(f32, Line)>,
    pub pops: Vec<Pop>,
    pub turn: u32,
    rng: Rng,
    met: Vec<Who>,
}

const LONG_AGO: f32 = -100.0;
pub const MY_LIFE: i32 = 10;

fn actor(who: Who, at: Pos, life: i32) -> Actor {
    Actor {
        who,
        at,
        from: at,
        moved: LONG_AGO,
        struck: None,
        hurt: LONG_AGO,
        life,
    }
}

/// The river's middle at row `y`.
fn river(y: i32) -> f32 {
    let y = y as f32;
    38.0 + 3.4 * (y * 0.19 + 0.6).sin() + 1.3 * (y * 0.47).sin()
}

struct Maker {
    seed: u64,
    tiles: Vec<Tile>,
}

fn index(at: Pos) -> Option<usize> {
    let (x, y) = at;
    (x >= 0 && y >= 0 && x < WIDE && y < HIGH).then(|| (y * WIDE + x) as usize)
}

impl Maker {
    fn put(&mut self, at: Pos, f: impl FnOnce(&mut Tile)) {
        if let Some(t) = index(at).and_then(|i| self.tiles.get_mut(i)) {
            f(t);
        }
    }

    fn chance(&self, salt: u64, at: Pos) -> f32 {
        unit(cell(self.seed, salt, at.0, at.1))
    }

    fn land(&mut self) {
        let noise = Noise::gradient(self.seed, 1);
        let layers = Fractal::new(3);
        for y in 0..HIGH {
            for x in 0..WIDE {
                let at = (x, y);
                let rough = layers.fbm(&noise, f64::from(x) * 0.13, f64::from(y) * 0.13);
                let off = (x as f32 - river(y)).abs() + rough * 1.6;
                let peak = 6.5 + rough * 7.0 + if x > 46 { 1.5 } else { 0.0 } - y as f32;
                let ground = if off < 2.7 {
                    Ground::Water
                } else if off < 3.7 {
                    Ground::Shallow
                } else if off < 6.2 + rough * 3.0 {
                    Ground::Sand
                } else if peak > 3.4 {
                    Ground::Snow
                } else if peak > 0.0 {
                    Ground::Mountain
                } else if peak > -1.4 {
                    Ground::Rock
                } else if x > 45 && rough > -0.02 {
                    Ground::Moss
                } else if rough > 0.33 {
                    Ground::Soil
                } else {
                    Ground::Grass
                };
                self.put(at, |t| t.ground = ground);
                let c = self.chance(2, at);
                let thing = match ground {
                    Ground::Grass if x < 34 && c < 0.035 => Some(Thing::Peach),
                    Ground::Grass if c < 0.09 => Some(Thing::Flower),
                    Ground::Grass if x > 45 && c < 0.24 => Some(Thing::Pine),
                    Ground::Moss if c < 0.30 && y < 33 => Some(Thing::Bamboo),
                    Ground::Moss if c < 0.34 => Some(Thing::Pine),
                    Ground::Moss if c < 0.38 => Some(Thing::Mushroom),
                    Ground::Rock if c < 0.22 => Some(Thing::Boulder),
                    Ground::Rock if c < 0.40 => Some(Thing::Pine),
                    Ground::Sand if off > 5.0 && c < 0.13 => Some(Thing::Willow),
                    Ground::Shallow if c < 0.22 => Some(Thing::Reed),
                    Ground::Shallow if c < 0.34 => Some(Thing::Lotus),
                    _ => None,
                };
                self.put(at, |t| t.thing = thing);
            }
        }
    }

    fn fields(&mut self) {
        for y in 29..41 {
            for x in 5..27 {
                let bank = (y - 29) % 4 == 0 || (x - 5) % 7 == 0;
                self.put((x, y), |t| {
                    t.ground = if bank { Ground::Soil } else { Ground::Paddy };
                    t.thing = (!bank && (x + y * 3) % 2 == 0).then_some(Thing::Rice);
                });
            }
        }
    }

    fn road(&mut self) {
        for x in 0..TEMPLE.0 {
            let wet = (x as f32 - river(ROAD)).abs() < 5.0;
            for y in ROAD..ROAD + 2 {
                self.put((x, y), |t| {
                    t.ground = if wet { Ground::Bridge } else { Ground::Road };
                    t.thing = None;
                });
            }
        }
        for y in ROAD..30 {
            self.put((15, y), |t| (t.ground, t.thing) = (Ground::Road, None));
        }
    }

    /// Walls round a floor; `door` is a gap in them.
    fn house(&mut self, id: u8, (x0, y0): Pos, (w, h): (i32, i32), door: Pos) {
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                let edge = x == x0 || y == y0 || x == x0 + w - 1 || y == y0 + h - 1;
                self.put((x, y), |t| {
                    *t = Tile {
                        ground: if edge { Ground::Wall } else { Ground::Floor },
                        thing: None,
                        house: Some(id),
                        blood: false,
                    };
                });
            }
        }
        self.put(door, |t| {
            (t.ground, t.thing) = (Ground::Floor, Some(Thing::Door))
        });
        // The way from the door to the road.
        for y in door.1.min(ROAD) + 1..ROAD {
            self.put((door.0, y), |t| (t.ground, t.thing) = (Ground::Road, None));
        }
    }

    fn village(&mut self) {
        self.house(1, (12, 14), (10, 7), (18, 20));
        self.house(2, (3, 15), (7, 6), (6, 20));
        self.house(3, (24, 13), (7, 6), (27, 18));
        self.house(4, (18, 26), (0, 0), (-1, -1));
        for (at, thing) in [
            ((14, 16), Thing::Bed),
            ((19, 16), Thing::Table),
            ((20, 16), Thing::Wine),
            ((13, 19), Thing::Lantern),
            ((16, 22), Thing::Lantern),
            ((20, 22), Thing::Lantern),
            ((8, 22), Thing::Lantern),
            ((25, 20), Thing::Lantern),
            ((31, 22), Thing::Lantern),
            ((31, 25), Thing::Lantern),
            ((45, 22), Thing::Lantern),
            ((45, 25), Thing::Lantern),
            ((22, 21), Thing::Well),
            ((23, 26), Thing::Fire),
            ((56, 22), Thing::Lantern),
        ] {
            self.put(at, |t| {
                t.thing = Some(thing);
                if t.house.is_none() {
                    t.ground = Ground::Soil;
                }
            });
        }
    }

    fn temple(&mut self) {
        let (x0, y0, x1, y1) = (60, 15, 73, 28);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let edge = x == x0 || y == y0 || x == x1 || y == y1;
                let gate = x == x0 && (ROAD..ROAD + 2).contains(&y);
                self.put((x, y), |t| {
                    *t = Tile {
                        ground: if gate {
                            Ground::Road
                        } else if edge {
                            Ground::Wall
                        } else {
                            Ground::Floor
                        },
                        thing: None,
                        house: None,
                        blood: false,
                    };
                });
            }
        }
        for (at, thing) in [
            ((59, 22), Thing::Lantern),
            ((59, 25), Thing::Lantern),
            ((67, 17), Thing::Buddha),
            ((66, 19), Thing::Incense),
            ((68, 19), Thing::Incense),
            ((62, 17), Thing::Lantern),
            ((71, 17), Thing::Lantern),
            ((62, 26), Thing::Lantern),
            ((71, 26), Thing::Lantern),
            ((67, 25), Thing::Lotus),
        ] {
            self.put(at, |t| t.thing = Some(thing));
        }
    }
}

/// Whether nothing walls `a` off from `b`.
fn clear(tiles: &[Tile], a: Pos, b: Pos) -> bool {
    let steps = (b.0 - a.0).abs().max((b.1 - a.1).abs());
    (1..steps).all(|i| {
        let t = i as f32 / steps as f32;
        let x = a.0 as f32 + (b.0 - a.0) as f32 * t;
        let y = a.1 as f32 + (b.1 - a.1) as f32 * t;
        index((x.round() as i32, y.round() as i32))
            .and_then(|i| tiles.get(i))
            .is_none_or(|t| t.ground != Ground::Wall)
    })
}

fn lamps(tiles: &[Tile]) -> Vec<f32> {
    let mut lamp = vec![0.0f32; tiles.len()];
    for y in 0..HIGH {
        for x in 0..WIDE {
            let Some(reach) = index((x, y))
                .and_then(|i| tiles.get(i))
                .and_then(|t| t.thing)
                .and_then(Thing::shines)
            else {
                continue;
            };
            let r = reach.ceil() as i32;
            for v in y - r..=y + r {
                for u in x - r..=x + r {
                    let far = ((u - x) as f32).hypot((v - y) as f32) / reach;
                    if far < 1.0
                        && let Some(l) = index((u, v)).and_then(|i| lamp.get_mut(i))
                        && clear(tiles, (x, y), (u, v))
                    {
                        let near = 1.0 - far;
                        *l = 1.0 - (1.0 - *l) * (1.0 - near * near);
                    }
                }
            }
        }
    }
    lamp
}

impl World {
    pub fn new(seed: u64) -> World {
        let bare = Tile {
            ground: Ground::Grass,
            thing: None,
            house: None,
            blood: false,
        };
        let mut make = Maker {
            seed,
            tiles: vec![bare; (WIDE * HIGH) as usize],
        };
        make.land();
        make.fields();
        make.road();
        make.village();
        make.temple();
        let tiles = make.tiles;
        let mut world = World {
            seed,
            lamp: lamps(&tiles),
            tiles,
            actors: vec![
                actor(Who::Me, START, MY_LIFE),
                actor(Who::Tiger, (53, 21), 9),
                actor(Who::Merchant, (24, 22), 5),
                actor(Who::Child, (28, 25), 3),
                actor(Who::Dog, (27, 26), 3),
                actor(Who::Hen, (11, 25), 1),
                actor(Who::Hen, (12, 27), 1),
                actor(Who::Ox, (17, 34), 8),
                actor(Who::Fish, (37, 19), 1),
                actor(Who::Fish, (38, 28), 1),
                actor(Who::Fish, (36, 32), 1),
                actor(Who::Crane, (33, 30), 2),
                actor(Who::Monk, (64, 20), 5),
                actor(Who::Ghost, (70, 33), 5),
            ],
            log: Vec::new(),
            pops: Vec::new(),
            turn: 0,
            rng: Rng::stream(seed, 7, 0),
            met: Vec::new(),
        };
        // Whoever would stand in a tree or a wall has the tile cleared.
        for i in 0..world.actors.len() {
            let Some((who, at)) = world.actors.get(i).map(|a| (a.who, a.at)) else {
                continue;
            };
            if let Some(t) = index(at).and_then(|i| world.tiles.get_mut(i)) {
                t.thing = None;
                if who == Who::Fish {
                    t.ground = Ground::Water;
                } else if t.ground.blocks() {
                    t.ground = Ground::Grass;
                }
            }
        }
        world.say(
            0.0,
            say::plain("天亮了，该上路了。", "Day breaks. Time to set out."),
        );
        world
    }

    pub fn tile(&self, at: Pos) -> Option<&Tile> {
        index(at).and_then(|i| self.tiles.get(i))
    }

    pub fn lamp(&self, at: Pos) -> f32 {
        index(at)
            .and_then(|i| self.lamp.get(i))
            .copied()
            .unwrap_or(0.0)
    }

    pub fn me(&self) -> Option<&Actor> {
        self.actors.first()
    }

    pub fn my_place(&self) -> Pos {
        self.me().map_or(START, |a| a.at)
    }

    /// The ground as it is seen: a roof over a house I am not in.
    pub fn roofed(&self, at: Pos) -> bool {
        let inside = self.tile(self.my_place()).and_then(|t| t.house);
        self.tile(at)
            .is_some_and(|t| t.house.is_some() && t.house != inside && t.thing != Some(Thing::Door))
    }

    pub fn say(&mut self, now: f32, line: Line) {
        self.log.push((now, line));
    }

    fn standing(&self, at: Pos) -> Option<usize> {
        self.actors.iter().position(|a| a.life > 0 && a.at == at)
    }

    /// Whether `who` can be at `at`: fish in water, the rest on land.
    fn open(&self, who: Who, at: Pos) -> bool {
        self.tile(at).is_some_and(|t| match who {
            Who::Fish => t.ground == Ground::Water,
            _ => !t.blocks(),
        })
    }

    /// I step by `(dx, dy)`, or strike who stands there (a friend changes
    /// places with me); then everyone else takes a turn. False when the
    /// way is blocked: no turn passes.
    pub fn go(&mut self, dx: i32, dy: i32, now: f32) -> bool {
        let from = self.my_place();
        let to = (from.0 + dx, from.1 + dy);
        if (dx, dy) != (0, 0) {
            match self.standing(to).filter(|i| *i != 0) {
                Some(i) if self.actors.get(i).is_some_and(|a| a.who.hostile()) => {
                    self.strike(0, i, now);
                }
                Some(i) => {
                    self.walk(i, from, now);
                    self.walk(0, to, now);
                }
                None if self.open(Who::Me, to) => self.walk(0, to, now),
                None => return false,
            }
        }
        self.turn += 1;
        for i in 1..self.actors.len() {
            self.think(i, now);
        }
        true
    }

    fn walk(&mut self, i: usize, to: Pos, now: f32) {
        if let Some(a) = self.actors.get_mut(i) {
            (a.from, a.at, a.moved) = (a.at, to, now);
        }
    }

    fn strike(&mut self, i: usize, j: usize, now: f32) {
        let (Some(who), Some((whom, at))) = (
            self.actors.get(i).map(|a| a.who),
            self.actors.get(j).map(|a| (a.who, a.at)),
        ) else {
            return;
        };
        let part = self.rng.pick(&PARTS).copied().unwrap_or(PARTS[0]);
        let (deeds, with, most) = match who {
            Who::Me => ([SLASH, STAB], Some(IRON_SWORD), 3),
            _ => ([BITE, CLAW], None, 2),
        };
        let deed = self.rng.pick(&deeds).copied().unwrap_or(deeds[0]);
        let harm = 1 + self.rng.below(most) as i32;
        self.say(now, say::strike(who, deed, whom, part, with));
        self.pops.push(Pop {
            at,
            when: now,
            harm: harm as u32,
            mine: j == 0,
        });
        if let Some(a) = self.actors.get_mut(i) {
            a.struck = Some((now, at));
        }
        let mut dead = false;
        if let Some(b) = self.actors.get_mut(j) {
            // (I cannot die yet: there is no game to lose so far.)
            b.life = (b.life - harm).max(i32::from(j == 0));
            b.hurt = now;
            dead = b.life <= 0;
        }
        if let Some(t) = index(at).and_then(|i| self.tiles.get_mut(i)) {
            t.blood |= harm > 1;
        }
        if dead {
            self.say(now, say::death(whom));
        }
    }

    fn think(&mut self, i: usize, now: f32) {
        let Some((who, at)) = self
            .actors
            .get(i)
            .filter(|a| a.life > 0)
            .map(|a| (a.who, a.at))
        else {
            return;
        };
        let me = self.my_place();
        let (dx, dy) = (me.0 - at.0, me.1 - at.1);
        let far = dx.abs().max(dy.abs());
        if far <= 8 && !self.met.contains(&who) {
            let measure = match who {
                Who::Tiger => Some("只"),
                Who::Merchant => Some("个"),
                Who::Monk => Some("位"),
                _ => None,
            };
            if let Some(measure) = measure {
                self.met.push(who);
                self.say(now, say::sight(who, measure));
            }
        }
        let step = if who.hostile() {
            if dx.abs() + dy.abs() == 1 {
                self.strike(i, 0, now);
                return;
            }
            if far > 8 {
                return;
            }
            if dx.abs() >= dy.abs() {
                (dx.signum(), 0)
            } else {
                (0, dy.signum())
            }
        } else {
            if !self.rng.chance(0.22) {
                return;
            }
            let ways = [(1, 0), (-1, 0), (0, 1), (0, -1)];
            self.rng.pick(&ways).copied().unwrap_or((0, 0))
        };
        let to = (at.0 + step.0, at.1 + step.1);
        if self.open(who, to) && self.standing(to).is_none() {
            self.walk(i, to, now);
        }
    }

    /// The first step of a shortest way from where I stand to `goal`,
    /// round whoever is friendly and through whoever is not.
    pub fn way(&self, goal: Pos) -> Option<Pos> {
        let start = self.my_place();
        let mut been = vec![false; self.tiles.len()];
        let mut next = VecDeque::from([goal]);
        while let Some(at) = next.pop_front() {
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let to = (at.0 + dx, at.1 + dy);
                if to == start {
                    return Some((-dx, -dy));
                }
                if to != goal
                    && self.open(Who::Me, to)
                    && let Some(b) = index(to).and_then(|i| been.get_mut(i))
                    && !*b
                {
                    *b = true;
                    next.push_back(to);
                }
            }
        }
        None
    }

    /// What is most worth a look near me: a foe, then anyone, then the
    /// nearest thing with a name of its own.
    pub fn notable(&self) -> Option<(char, crate::lexicon::Noun, bool)> {
        let me = self.my_place();
        let far = |at: Pos| (at.0 - me.0).abs().max((at.1 - me.1).abs());
        let seen = |a: &&Actor| a.life > 0 && a.who != Who::Me && !self.roofed(a.at);
        let foe = self
            .actors
            .iter()
            .filter(seen)
            .find(|a| a.who.hostile() && far(a.at) <= 6);
        let near = || {
            let all = self.actors.iter().filter(seen).filter(|a| far(a.at) <= 3);
            all.min_by_key(|a| far(a.at))
        };
        if let Some(a) = foe.or_else(near) {
            return Some((a.who.glyph(), a.who.noun(), a.who.hostile()));
        }
        let mut best: Option<(i32, Thing)> = None;
        for y in me.1 - 3..=me.1 + 3 {
            for x in me.0 - 3..=me.0 + 3 {
                if let Some(thing) = self.tile((x, y)).and_then(|t| t.thing)
                    && !self.roofed((x, y))
                    && best.is_none_or(|(d, _)| far((x, y)) < d)
                {
                    best = Some((far((x, y)), thing));
                }
            }
        }
        let noun = match best {
            Some((_, thing)) => thing.noun(),
            None => self.tile(me)?.ground.noun(),
        };
        Some((noun.zh.chars().next()?, noun, false))
    }
}
