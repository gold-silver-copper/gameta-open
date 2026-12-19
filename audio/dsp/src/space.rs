//! One room a whole band stands in, and the microphones in it.
//!
//! A send to a reverb gives each part more or less of a room; nothing
//! stands anywhere. Here the room is a box of air with six surfaces, the
//! players stand at places in it, and two microphones stand at places too.
//! What a microphone hears of a player is three things:
//!
//! - the direct sound: later by the distance over the speed of sound,
//!   quieter by one over the distance, and by what the microphone's pattern
//!   makes of the direction it comes from;
//! - the early reflections: the same sound by way of the floor, the walls
//!   and the ceiling. A wall is a mirror, so a path that struck it is a
//!   straight path from the player's image behind it (the image-source
//!   method): each has its own distance, so its own delay and level, its
//!   own direction at the microphone, and has lost what the surfaces it
//!   struck absorb, band by band. These say where the player is and how big
//!   the room is;
//! - the late field: once the images are too many to hear apart they are
//!   the room's tail, the same for every player. The crate's own late
//!   reverb ([`Reverb`]) makes it, set from the room.
//!
//! **How many images.** Up to two reflections ([`MOST_ORDER`]): the direct
//! path, the six images of one surface and the eighteen of two, 25 paths a
//! player a microphone. The first six say where the walls are; the next
//! eighteen fill the gap before the tail is dense. A third reflection would
//! add 38 more paths, each weaker again, which the tail stands in for.
//! With eight players that is 400 paths a sample; with one reflection, 112.
//!
//! **Bands.** Three: lows, middle and highs, meeting through first-order
//! slopes at 250 Hz and 3 kHz ([`TURNS`], the late reverb's own). A path's
//! level in each band is one number, so the paths are not filtered one by
//! one: each microphone adds its paths up three times over, once a band,
//! and the three sums are split and joined by one pair of filters. The
//! split is two first-order low-passes whose three parts add up to exactly
//! the input, and it never passes more than the loudest of its three bands.
//!
//! **Between samples.** A path's delay is read by the one cubic (four
//! points, third-order Lagrange, [`crate::ring::lagrange`]): exact on a
//! sample; half-way between two it is 0.07 dB down at an eighth of the
//! rate, 1.1 dB at a quarter, 4.6 dB at 0.36 of it (16 kHz at 44.1 kHz).
//! A path is read once, not round and round, so that is all it loses.
//!
//! **The tail.** Eyring's decay time, not Sabine's, because Eyring's is the
//! image method's own: images arrive `4 pi c^3 t^2 / V` a second, each
//! `1 / (c t)^2` strong and `(1 - a)` weaker for each of the `c t S / 4 V`
//! surfaces it struck, which is a power of `4 pi c / V` a second falling
//! 60 dB in `24 ln 10 V / (c (-S ln(1 - a) + 4 m V))` seconds (`a` the mean
//! absorption, `m` the air's). So the tail's level is not a knob: it is
//! that power, and it continues what the images began. (Sabine's time is
//! the same for a live room and wrong for a dead one: it gives a room that
//! absorbs everything a tail.) The tail is measured when the room is made
//! (a click through it in each band) and set to that level; it begins
//! where a full set of images would outnumber those kept
//! ([`Space::late_from`]). At the microphones it is a diffuse field: alike
//! in both at low frequencies and unrelated at high, crossing over where
//! the spacing is about a third of a wavelength (the reverb's two sides
//! are unrelated; the right microphone is given the left's lows); a
//! cardioid hears a third of its power.
//!
//! **Where its laws hold.** The tail is the room's average: it is as loud
//! wherever anyone stands. The images are not: by a wall or in a corner
//! they arrive nearly in step with the direct sound, and a microphone
//! there hears more than the direct sound alone (in the lows several times
//! its energy, as a real corner gives; never more than every path arriving
//! in step would bring, which is tested). So at one place the reflections
//! differ from the formula: measured in a live room (6 by 5 by 3 m), a
//! larger one and a hall, in the open, by a wall, in a corner and with the
//! pair in the corner too, they are within 3 dB of it in the middle. In
//! the lows (under 180 Hz) they are within 3 dB of it in the open where
//! the room's lows are a diffuse field (its Schroeder frequency,
//! `2000 sqrt(T / V)`, well under them: a hall's is 37 Hz); by a wall or
//! in a corner, and anywhere in a room whose lows are a few modes (the
//! live room's Schroeder frequency is 150 Hz: its images add partly in
//! step even in the open, 4 dB over the formula, and its tail has few
//! modes in its lowest octave), from 2 dB under to 6 dB over. What arrives
//! either side of where the tail takes over is within 3 dB of the formula
//! at every one of those places, in the lows and in the middle. A booth (2 by 1.5 by
//! 2.2 m, a mean free path of 1.2 m) is past that: 7 dB at the join, and
//! its lows up to 12 dB over (it is smaller than the waves). Rooms with a
//! mean free path of 2.9 m and over are inside the laws; between, nothing
//! is promised.
//!
//! **What it costs.** On one core of a CI machine at 44.1 kHz, eight
//! players all sounding: 0.082 s a second of sound followed through two
//! reflections, 0.043 s through one, 0.030 s with none (the tail alone is
//! 0.022 s, the late reverb's own cost), and 0.18 s with all eight walking
//! at once. A player silent for longer than the longest path costs nothing.
//!
//! Its limits are the late reverb's: its highs cannot ring longer than its
//! middle nor its lows more than twice as long, and a room deader than
//! 0.05 s is given that with the energy of its own time
//! ([`Space::decay`] is what it does; [`Room::decay`] what the room asks).

use crate::filter::{Biquad, TINY};
use crate::part::Part;
use crate::reverb::Reverb;
use crate::ring::Ring;
use std::f32::consts::{LN_10, PI};

/// The speed of sound (m/s).
pub const SOUND: f32 = 343.0;
/// The least distance (m): a player nearer a microphone than this is heard
/// as from here, so one at the microphone's own place is 20 dB over one at
/// a metre and no more.
pub const LEAST: f32 = 0.1;
/// Lows, middle, highs.
pub const BANDS: usize = 3;
/// Where the bands meet (Hz).
pub const TURNS: [f32; 2] = [250.0, 3_000.0];
/// The most players a room is made for.
pub const MOST_SOURCES: usize = 16;
/// The most surfaces a path strikes before it is left to the tail.
pub const MOST_ORDER: usize = 2;

/// The shortest and longest side a room has (m).
const SIDES: (f32, f32) = (1.0, 60.0);
/// How near a surface a player or a microphone may stand (m).
const EDGE: f32 = 0.01;
/// The least a surface absorbs.
const HARDEST: f32 = 0.005;
/// A player's place is moved every this many samples, and each path glides
/// to its new delay and level over them.
const STEP: u32 = 32;
/// Seconds a player takes to walk most of the way to a new place, and the
/// fastest a player moves (m/s: under a quarter tone of Doppler).
const WALK: f32 = 0.15;
const MOST_SPEED: f32 = 5.0;
/// Nearer its new place than this (m), a player has arrived.
const ARRIVED: f32 = 1e-4;
/// The loudest sample taken in.
const MOST: f32 = 1e6;
/// The natural logarithm of a million: 60 dB of power.
const SIXTY: f64 = 13.815_510_557_964_274;
/// The late reverb's lines at size 1 are this long on average (s), and a
/// click through it is at full strength about this long after (s).
const LINE: f32 = 0.0412;
const RAMP: f32 = 0.09;
/// The shortest decay the late reverb is asked for (s), and the shortest
/// a room has before it has no tail at all.
const SHORTEST: f32 = 0.05;
const DEAD: f32 = 0.002;
/// The tail is measured under this share of the rate, where the reverb's
/// lines read cleanly.
const CLEAN: f32 = 0.08;
/// The sinc of two microphones' diffuse field is a half where their
/// spacing is this share of a wavelength.
const HALF_ALIKE: f32 = 0.3016;

/// What a surface absorbs of the power that strikes it, by band (0 a
/// mirror, 1 an open window).
pub type Surface = [f32; BANDS];

/// Painted concrete or brick.
pub const CONCRETE: Surface = [0.01, 0.02, 0.03];
/// Plasterboard on studs: it gives at low frequencies.
pub const PLASTER: Surface = [0.14, 0.06, 0.04];
/// A wooden floor on joists.
pub const WOOD: Surface = [0.15, 0.10, 0.07];
/// A window or a glass door.
pub const GLASS: Surface = [0.30, 0.15, 0.06];
/// Thick carpet on a hard floor.
pub const CARPET: Surface = [0.05, 0.30, 0.65];
/// A heavy curtain hung in folds.
pub const CURTAIN: Surface = [0.14, 0.55, 0.70];
/// A ceiling of acoustic tiles.
pub const TILES: Surface = [0.40, 0.70, 0.75];
/// Fifty millimetres of foam or mineral wool.
pub const FOAM: Surface = [0.25, 0.85, 0.95];
/// Upholstered seats, empty.
pub const SEATS: Surface = [0.30, 0.60, 0.60];
/// Nothing there: all of it goes out.
pub const OPEN: Surface = [1.0, 1.0, 1.0];
/// What air at 20 degrees and half humidity takes from a sound (dB a
/// metre, by band).
pub const AIR: [f32; BANDS] = [0.001, 0.005, 0.05];

type V = [f32; 3];

fn zip3([a, b, c]: V, [x, y, z]: V, f: impl Fn(f32, f32) -> f32) -> V {
    [f(a, x), f(b, y), f(c, z)]
}

fn sub(a: V, b: V) -> V {
    zip3(a, b, |p, q| p - q)
}

fn dot([a, b, c]: V, [x, y, z]: V) -> f32 {
    a * x + b * y + c * z
}

/// `p` held inside a room of `size` (a coordinate that is no number is the
/// middle).
fn within(p: V, size: V) -> V {
    zip3(p, size, |x, side| {
        if x.is_finite() {
            x.clamp(EDGE, side - EDGE)
        } else {
            0.5 * side
        }
    })
}

/// `x` held to `low..=high` (one that is no number is `low`).
fn hold(x: f32, low: f32, high: f32) -> f32 {
    if x.is_nan() { low } else { x.clamp(low, high) }
}

/// A room with square corners.
///
/// Places in it are metres from one bottom corner: across (from the left
/// wall, as the microphones face), away (from the wall behind them) and up
/// (from the floor).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    /// How wide, deep and high (m; each held to 1..60).
    pub size: [f32; 3],
    /// The left and right walls, the wall behind the microphones and the
    /// one they face, the floor and the ceiling.
    pub walls: [Surface; 6],
    /// What the air takes (dB a metre, by band).
    pub air: [f32; BANDS],
}

impl Room {
    /// A vocal booth: foam on every wall but the glass door, carpet.
    pub const BOOTH: Room = Room {
        size: [2.0, 1.5, 2.2],
        walls: [FOAM, FOAM, GLASS, FOAM, CARPET, FOAM],
        air: AIR,
    };
    /// A studio's live room: a wooden floor, plaster walls, a curtain
    /// across the far wall, tiles overhead.
    pub const LIVE: Room = Room {
        size: [6.0, 5.0, 3.0],
        walls: [PLASTER, PLASTER, PLASTER, CURTAIN, WOOD, TILES],
        air: AIR,
    };
    /// A hall: seats on the floor, plaster all round.
    pub const HALL: Room = Room {
        size: [30.0, 20.0, 12.0],
        walls: [PLASTER, PLASTER, PLASTER, PLASTER, SEATS, PLASTER],
        air: AIR,
    };

    /// The room as it is built: its sides held to 1..60 m, each surface to
    /// 0.005..1, the air to 0..1 dB a metre (one that is no number is the
    /// least of its range).
    pub fn held(self) -> Room {
        Room {
            size: self.size.map(|side| hold(side, SIDES.0, SIDES.1)),
            walls: self.walls.map(|wall| wall.map(|a| hold(a, HARDEST, 1.0))),
            air: self.air.map(|db| hold(db, 0.0, 1.0)),
        }
    }

    /// Each surface's area (m2), in the order of `walls`.
    fn areas(&self) -> [f32; 6] {
        let [w, d, h] = self.size;
        [d * h, d * h, w * h, w * h, w * d, w * d]
    }

    /// The air in it (m3).
    pub fn volume(&self) -> f32 {
        let [w, d, h] = self.held().size;
        w * d * h
    }

    /// All its surfaces (m2).
    pub fn surface(&self) -> f32 {
        self.held().areas().iter().sum()
    }

    /// How far a sound goes between one surface and the next, on average
    /// (m): four times the volume over the surface.
    pub fn mean_free(&self) -> f32 {
        4.0 * self.volume() / self.surface()
    }

    /// What its surfaces absorb on average, by band (each weighed by its
    /// area).
    pub fn absorbs(&self) -> [f32; BANDS] {
        let room = self.held();
        let mut sum = [0.0; BANDS];
        for (wall, area) in room.walls.iter().zip(room.areas()) {
            for (s, a) in sum.iter_mut().zip(wall) {
                *s += a * area;
            }
        }
        let all = room.surface();
        sum.map(|s| s / all)
    }

    /// The air's share of the absorbing area, by band (m2): four times its
    /// loss of power a metre times the volume.
    fn airs(&self) -> [f32; BANDS] {
        let room = self.held();
        let volume = room.volume();
        room.air.map(|db| 4.0 * db * LN_10 / 10.0 * volume)
    }

    /// The area that absorbs as Eyring counts it, by band (m2): the
    /// surfaces' `-S ln(1 - a)` and the air's.
    fn eyring(&self) -> [f32; BANDS] {
        let surface = self.surface();
        let mut area = self
            .absorbs()
            .map(|a| -surface * (1.0 - a).max(1e-9).ln());
        for (a, air) in area.iter_mut().zip(self.airs()) {
            *a += air;
        }
        area
    }

    /// Seconds its sound takes to fall 60 dB, by band: Eyring's, with the
    /// air's loss. What the tail is set to.
    pub fn decay(&self) -> [f32; BANDS] {
        let volume = self.volume();
        self.eyring()
            .map(|area| SIXTY as f32 * 4.0 * volume / (SOUND * area))
    }

    /// The same by Sabine's formula (the surfaces' `S a` for Eyring's
    /// `-S ln(1 - a)`): longer, and far too long for a dead room.
    pub fn sabine(&self) -> [f32; BANDS] {
        let (volume, surface) = (self.volume(), self.surface());
        let mut area = self.absorbs().map(|a| surface * a);
        for (a, air) in area.iter_mut().zip(self.airs()) {
            *a += air;
        }
        area.map(|area| SIXTY as f32 * 4.0 * volume / (SOUND * area))
    }

    /// The power of all its reflections together against a direct sound's
    /// at one metre, by band, for a microphone that hears all round:
    /// `16 pi (1 - a) / A` (the room's tail from its first reflection on).
    pub fn reverberant(&self) -> [f32; BANDS] {
        let mut power = self.eyring().map(|area| 16.0 * PI / area);
        for (p, a) in power.iter_mut().zip(self.absorbs()) {
            *p *= 1.0 - a;
        }
        power
    }

    /// How far from a player (m) the direct sound is as strong as all the
    /// reflections together, by band: the critical distance.
    pub fn critical(&self) -> [f32; BANDS] {
        self.reverberant()
            .map(|power| power.max(1e-9).sqrt().recip())
    }
}

/// What a microphone hears of each direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pattern {
    /// All round alike.
    Omni,
    /// In front in full, to the side half (6 dB less), behind nothing.
    Cardioid,
}

impl Pattern {
    /// The share of it that hears pressure (all round); the rest hears the
    /// direction.
    fn round(self) -> f32 {
        match self {
            Pattern::Omni => 1.0,
            Pattern::Cardioid => 0.5,
        }
    }

    /// What it hears of a sound from every direction at once, in power,
    /// against one that hears all round.
    pub fn diffuse(self) -> f32 {
        let a = self.round();
        a * a + (1.0 - a) * (1.0 - a) / 3.0
    }
}

/// A microphone: where it is, which way it faces, and its pattern.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mic {
    pub at: [f32; 3],
    /// The way it faces (any length; one with none faces away from the
    /// wall behind it).
    pub aim: [f32; 3],
    pub pattern: Pattern,
}

impl Mic {
    /// One that hears all round, at `at`.
    pub fn omni(at: [f32; 3]) -> Mic {
        Mic {
            at,
            aim: [0.0, 1.0, 0.0],
            pattern: Pattern::Omni,
        }
    }

    /// A cardioid at `at` facing `aim`.
    pub fn cardioid(at: [f32; 3], aim: [f32; 3]) -> Mic {
        Mic {
            at,
            aim,
            pattern: Pattern::Cardioid,
        }
    }

    /// A spaced pair: two that hear all round, `apart` metres from each
    /// other across the room, about `middle`.
    pub fn spaced(middle: [f32; 3], apart: f32) -> [Mic; 2] {
        let [x, y, z] = middle;
        [-0.5, 0.5].map(|side| Mic::omni([x + side * apart, y, z]))
    }

    /// A near-coincident pair: two cardioids `apart` metres from each
    /// other about `middle`, each turned out by half of `spread` degrees
    /// from straight ahead (0.17 m and 110 degrees is the French radio's).
    pub fn crossed(middle: [f32; 3], apart: f32, spread: f32) -> [Mic; 2] {
        let [x, y, z] = middle;
        let (sin, cos) = (0.5 * spread).to_radians().sin_cos();
        [-1.0, 1.0].map(|side| {
            let at = [x + 0.5 * side * apart, y, z];
            Mic::cardioid(at, [side * sin, cos, 0.0])
        })
    }

    /// The microphone as the room has it: inside it, its aim one long.
    fn ear(&self, room: &Room) -> Ear {
        let long = dot(self.aim, self.aim).sqrt();
        let aim = if long.is_finite() && long > 1e-6 {
            self.aim.map(|a| a / long)
        } else {
            [0.0, 1.0, 0.0]
        };
        Ear {
            at: within(self.at, room.size),
            aim,
            round: self.pattern.round(),
            diffuse: self.pattern.diffuse(),
        }
    }
}

/// A microphone in its room.
#[derive(Clone, Copy, Debug)]
struct Ear {
    at: V,
    aim: V,
    round: f32,
    diffuse: f32,
}

/// A player's image behind the surfaces a path struck: where it is, given
/// the player (each coordinate kept or turned over, then moved by whole
/// rooms), what the surfaces left of the sound by band, and how many there
/// were.
#[derive(Clone, Copy, Debug)]
struct Image {
    sign: V,
    shift: V,
    keeps: [f32; BANDS],
    struck: usize,
}

/// Every image of a room that struck at most `order` surfaces, the direct
/// path first.
fn images(room: &Room, order: usize) -> Vec<Image> {
    // Along one side: the player itself; its image in the near wall and in
    // the far one; its images in both, either first. Each as (kept or
    // turned over, rooms moved, times it struck the near wall, the far).
    const WAYS: [(f32, f32, usize, usize); 5] = [
        (1.0, 0.0, 0, 0),
        (-1.0, 0.0, 1, 0),
        (-1.0, 2.0, 0, 1),
        (1.0, 2.0, 1, 1),
        (1.0, -2.0, 1, 1),
    ];
    let [w, d, h] = room.size;
    // What each surface leaves of a sound's pressure.
    let [left, right, behind, ahead, floor, ceiling] = room
        .walls
        .map(|wall| wall.map(|a| (1.0 - a).max(0.0).sqrt()));
    let mut all = Vec::new();
    for x in WAYS {
        for y in WAYS {
            for z in WAYS {
                let struck = x.2 + x.3 + y.2 + y.3 + z.2 + z.3;
                if struck > order {
                    continue;
                }
                let mut keeps = [1.0; BANDS];
                let hits = [
                    (left, x.2),
                    (right, x.3),
                    (behind, y.2),
                    (ahead, y.3),
                    (floor, z.2),
                    (ceiling, z.3),
                ];
                for (wall, times) in hits {
                    if times > 0 {
                        for (k, kept) in keeps.iter_mut().zip(wall) {
                            *k *= kept;
                        }
                    }
                }
                all.push(Image {
                    sign: [x.0, y.0, z.0],
                    shift: [x.1 * w, y.1 * d, z.1 * h],
                    keeps,
                    struck,
                });
            }
        }
    }
    all.sort_by_key(|image| image.struck);
    all
}

/// What every path is worked out with.
#[derive(Clone, Copy, Debug)]
struct Lay {
    rate: f32,
    /// What the air takes of a sound's pressure a metre, by band (nepers).
    air: [f32; BANDS],
    /// The longest delay a ring can be read at (samples).
    most: f32,
    /// The distance law taken out.
    flat: bool,
}

/// The path from a player at `from`, by way of `image`, to `ear`: its
/// delay in samples and its level by band.
fn path(lay: &Lay, image: &Image, from: V, ear: &Ear) -> (f32, [f32; BANDS]) {
    if lay.flat {
        let level = if image.struck == 0 { 1.0 } else { 0.0 };
        return (1.0, [level; BANDS]);
    }
    let turned = zip3(image.sign, from, |s, p| s * p);
    let seen = zip3(turned, image.shift, |p, s| p + s);
    let way = sub(seen, ear.at);
    let far = dot(way, way).sqrt();
    let d = far.max(LEAST);
    // (A player at the microphone's own place is in front of it.)
    let toward = if far > 1e-6 {
        dot(way, ear.aim) / far
    } else {
        1.0
    };
    let level = (ear.round + (1.0 - ear.round) * toward) / d;
    let mut gain = image.keeps;
    for (g, air) in gain.iter_mut().zip(lay.air) {
        *g *= level * (-air * d).exp();
    }
    ((d / SOUND * lay.rate).clamp(1.0, lay.most), gain)
}

/// One path as it is read: its delay and levels now, where they glide to
/// and by how much a sample, and the four samples and weights the delay
/// is read with.
#[derive(Clone, Copy, Debug, Default)]
struct Tap {
    delay: f32,
    gain: [f32; BANDS],
    to_delay: f32,
    to_gain: [f32; BANDS],
    step_delay: f32,
    step_gain: [f32; BANDS],
    whole: usize,
    weights: [f32; 4],
}

impl Tap {
    /// The samples and weights for its delay now: the one cubic's, the
    /// oldest sample's first.
    fn seat(&mut self) {
        let whole = self.delay as usize;
        let x = self.delay - whole as f32 + 1.0;
        self.whole = whole;
        self.weights = [
            x * (x - 1.0) * (x - 2.0) / 6.0,
            -x * (x - 1.0) * (x - 3.0) / 2.0,
            x * (x - 2.0) * (x - 3.0) / 2.0,
            -(x - 1.0) * (x - 2.0) * (x - 3.0) / 6.0,
        ];
    }

    /// Glides to `delay` and `gain` over `steps` samples.
    fn aim(&mut self, delay: f32, gain: [f32; BANDS], steps: f32) {
        self.to_delay = delay;
        self.to_gain = gain;
        self.step_delay = (delay - self.delay) / steps;
        for ((step, to), now) in self.step_gain.iter_mut().zip(gain).zip(self.gain) {
            *step = (to - now) / steps;
        }
    }

    /// One sample of the glide.
    fn glide(&mut self) {
        self.delay += self.step_delay;
        for (g, step) in self.gain.iter_mut().zip(self.step_gain) {
            *g += step;
        }
        self.seat();
    }

    /// The glide's last sample: exactly where it was going.
    fn land(&mut self) {
        self.delay = self.to_delay;
        self.gain = self.to_gain;
        self.seat();
    }

    /// There at once.
    fn put(&mut self, delay: f32, gain: [f32; BANDS]) {
        self.to_delay = delay;
        self.to_gain = gain;
        self.land();
    }

    /// What `window` (a ring's samples, the oldest first) held its delay
    /// ago.
    #[inline]
    fn read(&self, window: &[f32]) -> f32 {
        let start = window.len().saturating_sub(self.whole + 3);
        match window.get(start..start + 4) {
            Some(&[a, b, c, d]) => {
                let [wa, wb, wc, wd] = self.weights;
                a * wa + b * wb + c * wc + d * wd
            }
            _ => 0.0,
        }
    }
}

/// A player: what it played, where it stands and where it is walking to,
/// and its paths to the two microphones (an image's two together, the
/// direct path's first).
#[derive(Clone, Debug)]
struct Source {
    ring: Ring<f32>,
    at: V,
    to: V,
    taps: Vec<Tap>,
    /// Samples of its paths' glide left, and whether it is still walking.
    left: u32,
    walking: bool,
    /// Samples of silence it has played in a row: past the longest path
    /// its ring holds nothing, and its paths are not read.
    still: usize,
}

impl Source {
    /// Its paths for where it stands: at once, or glided to over `steps`
    /// samples.
    fn lay(&mut self, lay: &Lay, images: &[Image], ears: &[Ear; 2], steps: Option<u32>) {
        let (pairs, _) = self.taps.as_chunks_mut::<2>();
        for (pair, image) in pairs.iter_mut().zip(images) {
            for (tap, ear) in pair.iter_mut().zip(ears) {
                let (delay, gain) = path(lay, image, self.at, ear);
                match steps {
                    Some(steps) => tap.aim(delay, gain, steps as f32),
                    None => tap.put(delay, gain),
                }
            }
        }
        self.left = steps.unwrap_or(0);
    }
}

/// A first-order low-pass (the bilinear transform's, so what it leaves of
/// its input is exactly a first-order high-pass).
#[derive(Clone, Copy, Debug, Default)]
struct Pole {
    b: f32,
    a: f32,
    s: f32,
}

impl Pole {
    fn new(rate: f32, hz: f32) -> Pole {
        let k = (PI * hz.min(0.45 * rate) / rate).tan();
        Pole {
            b: k / (1.0 + k),
            a: (k - 1.0) / (1.0 + k),
            s: 0.0,
        }
    }

    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let y = self.b * x + self.s;
        let s = self.b * x - self.a * y;
        self.s = if s.abs() < TINY { 0.0 } else { s };
        y
    }
}

/// Three bands joined into one sound: the highs as they are, and through
/// a low-pass at each turn what the band under it has more than the one
/// over. Given one sound in all three it gives that sound back, and it
/// never passes more than the loudest band.
#[derive(Clone, Copy, Debug, Default)]
struct Join {
    low: Pole,
    high: Pole,
}

impl Join {
    fn new(rate: f32) -> Join {
        let [low, high] = TURNS;
        Join {
            low: Pole::new(rate, low),
            high: Pole::new(rate, high),
        }
    }

    #[inline]
    fn run(&mut self, [low, mid, high]: [f32; BANDS]) -> f32 {
        high + self.high.run(mid - high) + self.low.run(low - mid)
    }

    fn quiet(&self) -> bool {
        self.low.s == 0.0 && self.high.s == 0.0
    }

    fn reset(&mut self) {
        self.low.s = 0.0;
        self.high.s = 0.0;
    }
}

/// A first-order shelf: `low` at 0 Hz, `high` at half the rate, turning at
/// `k` (`tan(pi f / rate)`).
#[derive(Clone, Copy, Debug, Default)]
struct Shelf {
    b0: f32,
    b1: f32,
    a1: f32,
    s: f32,
}

impl Shelf {
    fn new(k: f32, low: f32, high: f32) -> Shelf {
        let d = 1.0 + k;
        Shelf {
            b0: (high + low * k) / d,
            b1: (low * k - high) / d,
            a1: (k - 1.0) / d,
            s: 0.0,
        }
    }

    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.s;
        let s = self.b1 * x - self.a1 * y;
        self.s = if s.abs() < TINY { 0.0 } else { s };
        y
    }
}

/// The room's tail: the late reverb, what it is fed by band, and what the
/// two microphones make of its two sides.
#[derive(Clone, Debug)]
struct Late {
    reverb: Reverb,
    /// The level each band is sent in at, and their joining.
    gain: [f32; BANDS],
    feed: Join,
    /// The left microphone hears one side of the reverb; the right hears
    /// the other with its lows given way to the first's (as much of them
    /// as `alike` says), so the two are as alike as a diffuse field is at
    /// two places, and as loud.
    alike: f32,
    same: Pole,
    other: Shelf,
    /// What each microphone's pattern hears of a diffuse field.
    level: [f32; 2],
    /// The decay times it was set to (s), and when it begins (s).
    decay: [f32; BANDS],
    from: f32,
}

/// What the late reverb gives for a click, set to fall 60 dB in `decay`
/// seconds in every band at `size`: its power a sample as if it had begun
/// at full strength on the click (read back from where it is dense), and
/// the sample it would have had to begin on, at that strength, to give as
/// much in all as it does.
fn tail(rate: f32, decay: f32, size: f32) -> Option<(f64, f64)> {
    let mut reverb = Reverb::new(rate);
    reverb.set(&[decay, 0.0, 1.0, 0.0, 0.0, 20.0, 0.0, size]);
    let clean = Biquad::lowpass(rate, CLEAN * rate, 0.707);
    let (mut left, mut right, mut alone) = (clean, clean, clean);
    let from = (0.2 * size * rate) as usize;
    let span = ((0.5 * decay).clamp(0.05, 0.25) * rate) as usize;
    let fall = (-SIXTY / (f64::from(decay) * f64::from(rate))).exp();
    let (mut all, mut inside, mut passed) = (0.0f64, 0.0f64, 0.0f64);
    for n in 0..from + span {
        let x = if n == 0 { 1.0 } else { 0.0 };
        let [l, r] = reverb.run([x, x]);
        let (l, r) = (f64::from(left.run(l)), f64::from(right.run(r)));
        let power = 0.5 * (l * l + r * r);
        all += power;
        if n >= from {
            inside += power;
        }
        passed += f64::from(alone.run(x)).powi(2);
    }
    let lost = 1.0 - fall;
    let expected = fall.powi(from as i32) * (1.0 - fall.powi(span as i32)) / lost;
    let power = inside / (passed * expected);
    let whole = all / passed + power * fall.powi((from + span) as i32) / lost;
    let begins = (whole * lost / power).ln() / fall.ln();
    (power.is_finite() && power > 0.0 && begins.is_finite()).then_some((power, begins))
}

impl Late {
    /// The tail of `room` for `ears`, after `count` images a player.
    fn new(rate: f32, room: &Room, ears: &[Ear; 2], count: usize) -> Option<Late> {
        let [low, mid, high] = room.decay();
        // (Surfaces that absorb everything send nothing back to make a
        // tail of.)
        if mid.is_nan() || mid < DEAD || room.absorbs().iter().all(|a| *a > 0.999) {
            return None;
        }
        // What the late reverb can do of those times.
        let mid_used = mid.clamp(SHORTEST, 30.0);
        let low_used = low.clamp(0.2 * mid_used, 2.0 * mid_used);
        let high_used = high.clamp(0.125 * mid_used, mid_used);
        let asked = [low, mid, high];
        let decay = [low_used, mid_used, high_used];
        // Its lines as long as the room's mean free path; and it begins
        // where a full set of images would outnumber those kept: at the
        // edge of a ball that holds as many rooms as there are images.
        let volume = room.volume();
        let ball = (0.75 * volume * count as f32 / PI).cbrt();
        let from = ball / SOUND;
        let size = (room.mean_free() / SOUND / LINE)
            .min(from / RAMP)
            .clamp(0.1, 2.0);
        let middle = tail(rate, mid_used, size)?;
        let begins = middle.1 as f32 / rate;
        let wait = (from - begins).clamp(0.0, 0.1);
        // The room's power a sample at the click: 4 pi c / V a second.
        let room_power = f64::from(4.0 * PI * SOUND / (volume * rate));
        let mut gain = [0.0; BANDS];
        for ((g, used), asked) in gain.iter_mut().zip(decay).zip(asked) {
            let (power, _) = if used == mid_used {
                middle
            } else {
                tail(rate, used, size)?
            };
            // As much in all as the room has left from where the tail
            // begins: what it has lost by then at its own time, against
            // what the reverb (which may not be set so short or so long)
            // gives from its own beginning.
            let gone = (-SIXTY * f64::from(wait + begins) / f64::from(asked.max(1e-6))).exp();
            let kept = (SIXTY * f64::from(begins) / f64::from(used)).exp();
            let share = f64::from((asked / used).clamp(0.0, 4.0));
            *g = (room_power * gone * kept * share / power).sqrt() as f32;
        }
        let mut reverb = Reverb::new(rate);
        let damp = ((1.0 - high_used / mid_used) / 0.875).clamp(0.0, 1.0);
        let bass = (low_used / mid_used).clamp(0.2, 2.0);
        reverb.set(&[mid_used, damp, bass, wait, 0.0, 20.0, 0.0, size]);
        // How alike the two hear a diffuse field: at one place, as their
        // patterns and aims say; apart, less the higher the frequency.
        let [a, b] = ears;
        let between = sub(a.at, b.at);
        let apart = dot(between, between).sqrt();
        let turn = if apart > 1e-4 {
            (HALF_ALIKE * SOUND / apart).min(0.45 * rate)
        } else {
            0.45 * rate
        };
        let k = (PI * turn / rate).tan();
        let turned = (1.0 - a.round) * (1.0 - b.round) * dot(a.aim, b.aim) / 3.0;
        let both = a.round * b.round + turned;
        let alike = (both / (a.diffuse * b.diffuse).sqrt()).clamp(0.0, 1.0);
        Some(Late {
            reverb,
            gain,
            feed: Join::new(rate),
            alike,
            same: Pole::new(rate, turn),
            other: Shelf::new(k, (1.0 - alike * alike).sqrt(), 1.0),
            level: [a.diffuse.sqrt(), b.diffuse.sqrt()],
            decay,
            from: wait + begins,
        })
    }

    #[inline]
    fn run(&mut self, x: f32) -> [f32; 2] {
        let fed = self.feed.run(self.gain.map(|g| g * x));
        let [u, v] = self.reverb.run([fed, fed]);
        let shared = self.alike * self.same.run(u) + self.other.run(v);
        let [left, right] = self.level;
        [u * left, shared * right]
    }

    fn quiet(&self) -> bool {
        self.reverb.quiet() && self.feed.quiet() && self.same.s == 0.0 && self.other.s == 0.0
    }

    fn reset(&mut self) {
        self.reverb.reset();
        self.feed.reset();
        self.same.s = 0.0;
        self.other.s = 0.0;
    }
}

/// What the two microphones hear, in its three parts.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heard {
    /// The players themselves.
    pub direct: [f32; 2],
    /// By way of one or two surfaces.
    pub early: [f32; 2],
    /// The room's tail.
    pub late: [f32; 2],
}

impl Heard {
    /// All of it: what the microphones give.
    pub fn all(&self) -> [f32; 2] {
        let [dl, dr] = self.direct;
        let [el, er] = self.early;
        let [ll, lr] = self.late;
        [dl + el + ll, dr + er + lr]
    }
}

/// A room with players at their places and a pair of microphones: one
/// sample of each player in, the two microphones out.
///
/// Everything it needs is made with it (a ring a player, long enough for
/// the longest path; the tail measured and set): running it allocates
/// nothing. A player may be moved ([`Space::place`]): it walks there, and
/// each of its paths glides to its new delay and level, so nothing clicks
/// (and what it plays meanwhile is bent in pitch a little, as a moving
/// player's is). A player silent for longer than the longest path costs
/// nothing until it plays again. Fed silence long enough, every part of
/// it is exactly zero and it rests until something is played.
#[derive(Clone, Debug)]
pub struct Space {
    room: Room,
    ears: [Ear; 2],
    images: Vec<Image>,
    sources: Vec<Source>,
    lay: Lay,
    /// Each microphone's direct sound and its reflections, joined from
    /// their bands.
    direct: [Join; 2],
    early: [Join; 2],
    late: Option<Late>,
    /// Where in a step of walking it is, how much of the way a player
    /// goes a step, and how far at most (m).
    tick: u32,
    walk: f32,
    stride: f32,
    /// Samples of silence taken in a row; past `span` (the longest path)
    /// with every filter and the tail at zero, it rests.
    still: usize,
    span: usize,
    resting: bool,
    /// The frame the next sample is at.
    now: u64,
}

impl Space {
    /// `room` at `rate` Hz, heard by `mics` (the left one first), with a
    /// player at each of `sources` (at most [`MOST_SOURCES`]), each path
    /// followed through at most `order` surfaces (at most [`MOST_ORDER`]).
    /// Places outside the room are held inside it.
    pub fn new(
        rate: f32,
        room: Room,
        mics: [Mic; 2],
        sources: &[[f32; 3]],
        order: usize,
    ) -> Space {
        let rate = crate::rate(rate);
        let room = room.held();
        let order = order.min(MOST_ORDER);
        let images = images(&room, order);
        let ears = mics.map(|mic| mic.ear(&room));
        let [w, d, h] = room.size;
        // (No path of so many reflections is longer than that many rooms
        // corner to corner, and one more.)
        let reach = (order + 1) as f32 * (w * w + d * d + h * h).sqrt();
        let span = (reach / SOUND * rate) as usize + 8;
        let lay = Lay {
            rate,
            air: room.air.map(|db| db * LN_10 / 20.0),
            most: (span - 4) as f32,
            flat: false,
        };
        let sources = sources
            .iter()
            .take(MOST_SOURCES)
            .map(|at| {
                let at = within(*at, room.size);
                let mut source = Source {
                    ring: Ring::new(span),
                    at,
                    to: at,
                    taps: vec![Tap::default(); 2 * images.len()],
                    left: 0,
                    walking: false,
                    still: usize::MAX,
                };
                source.lay(&lay, &images, &ears, None);
                source
            })
            .collect();
        let late = Late::new(rate, &room, &ears, images.len());
        let join = Join::new(rate);
        Space {
            room,
            ears,
            images,
            sources,
            lay,
            direct: [join; 2],
            early: [join; 2],
            late,
            tick: 0,
            walk: 1.0 - (-(STEP as f32) / (WALK * rate)).exp(),
            stride: MOST_SPEED * STEP as f32 / rate,
            still: 0,
            span,
            resting: true,
            now: 0,
        }
    }

    /// The same room with the distance law taken out: every player's
    /// direct sound as loud and as soon as every other's wherever it
    /// stands, no reflections of its own, and the tail under it. That is
    /// what a send to a reverb is; it is here to be told apart from a room
    /// (the bench's planted fault).
    pub fn undistanced(mut self) -> Space {
        self.lay.flat = true;
        for source in &mut self.sources {
            source.lay(&self.lay, &self.images, &self.ears, None);
        }
        self
    }

    /// The room as it was built.
    pub fn room(&self) -> Room {
        self.room
    }

    /// How many players it has.
    pub fn sources(&self) -> usize {
        self.sources.len()
    }

    /// How many paths a player has to each microphone (the direct one and
    /// its images).
    pub fn paths(&self) -> usize {
        self.images.len()
    }

    /// Seconds the tail takes to fall 60 dB, by band, as it is set: the
    /// room's ([`Room::decay`]) within what the late reverb can do. A room
    /// with no tail (one that absorbs everything) has none.
    pub fn decay(&self) -> Option<[f32; BANDS]> {
        self.late.as_ref().map(|late| late.decay)
    }

    /// Seconds after a sound that the tail is counted from: where it
    /// takes over from the images.
    pub fn late_from(&self) -> Option<f32> {
        self.late.as_ref().map(|late| late.from)
    }

    /// Where player `source` stands now (it may be walking).
    pub fn at(&self, source: usize) -> Option<[f32; 3]> {
        self.sources.get(source).map(|s| s.at)
    }

    /// Sends player `source` to `at` (held inside the room; a place that
    /// is no number, or a player there is none of, is ignored). It walks:
    /// most of the way in 0.15 s, never faster than 5 m/s. While the room
    /// rests it is there at once.
    pub fn place(&mut self, source: usize, at: [f32; 3]) {
        if !at.iter().all(|x| x.is_finite()) {
            return;
        }
        let Some(s) = self.sources.get_mut(source) else {
            return;
        };
        s.to = within(at, self.room.size);
        if self.resting {
            s.at = s.to;
            s.walking = false;
            s.lay(&self.lay, &self.images, &self.ears, None);
        } else {
            s.walking = true;
        }
    }

    /// The absolute frame the next sample is at (the tail's slow wander is
    /// a function of it).
    pub fn clock(&mut self, frame: u64) {
        self.now = frame;
        if let Some(late) = &mut self.late {
            late.reverb.clock(frame);
        }
    }

    /// Every player a step nearer where it is going, its paths set
    /// gliding; and whether the whole room has come to rest.
    fn steer(&mut self) {
        if self.still > self.span
            && self.direct.iter().chain(&self.early).all(Join::quiet)
            && self.late.as_ref().is_none_or(Late::quiet)
        {
            self.resting = true;
        }
        for source in &mut self.sources {
            if !source.walking {
                continue;
            }
            if self.resting {
                source.at = source.to;
                source.walking = false;
                source.lay(&self.lay, &self.images, &self.ears, None);
                continue;
            }
            let gap = sub(source.to, source.at);
            let far = dot(gap, gap).sqrt();
            if far < ARRIVED {
                source.at = source.to;
                source.walking = false;
            } else {
                let go = (far * self.walk).min(self.stride) / far;
                source.at = zip3(source.at, gap, |p, g| p + g * go);
            }
            source.lay(&self.lay, &self.images, &self.ears, Some(STEP));
        }
    }

    /// One sample of each player in (`x`, in the order they were given;
    /// one missing is silent, one that is no number is silence, and none
    /// is taken louder than a million), what the microphones hear of them
    /// out, in its three parts.
    pub fn heard(&mut self, x: &[f32]) -> Heard {
        let clean = |v: f32| {
            if v.is_finite() {
                v.clamp(-MOST, MOST)
            } else {
                0.0
            }
        };
        let now = self.now;
        self.now = now.wrapping_add(1);
        let silent = x
            .iter()
            .take(self.sources.len())
            .all(|v| clean(*v) == 0.0);
        if silent {
            if self.resting {
                return Heard::default();
            }
            self.still = self.still.saturating_add(1);
        } else {
            if self.resting {
                self.resting = false;
                if let Some(late) = &mut self.late {
                    late.reverb.clock(now);
                }
            }
            self.still = 0;
        }
        if self.tick == 0 {
            self.steer();
        }
        self.tick = (self.tick + 1) % STEP;
        let mut direct = [[0.0f32; BANDS]; 2];
        let mut early = [[0.0f32; BANDS]; 2];
        let mut all = 0.0;
        let span = self.span;
        for (k, source) in self.sources.iter_mut().enumerate() {
            let v = clean(x.get(k).copied().unwrap_or(0.0));
            all += v;
            if v == 0.0 {
                if source.still > span {
                    continue;
                }
                source.still += 1;
            } else {
                // (Its paths did not glide while they were not read.)
                if source.still > span && source.left > 0 {
                    source.taps.iter_mut().for_each(Tap::land);
                    source.left = 0;
                }
                source.still = 0;
            }
            source.ring.push(v);
            if source.left > 0 {
                source.left -= 1;
                if source.left == 0 {
                    source.taps.iter_mut().for_each(Tap::land);
                } else {
                    source.taps.iter_mut().for_each(Tap::glide);
                }
            }
            let window = source.ring.window(source.ring.len());
            let (pairs, _) = source.taps.as_chunks::<2>();
            let mut sums = &mut direct;
            for pair in pairs {
                for (sum, tap) in sums.iter_mut().zip(pair) {
                    let v = tap.read(window);
                    for (s, g) in sum.iter_mut().zip(tap.gain) {
                        *s += v * g;
                    }
                }
                sums = &mut early;
            }
        }
        let [dl, dr] = direct;
        let [el, er] = early;
        let [jdl, jdr] = &mut self.direct;
        let [jel, jer] = &mut self.early;
        Heard {
            direct: [jdl.run(dl), jdr.run(dr)],
            early: [jel.run(el), jer.run(er)],
            late: match &mut self.late {
                Some(late) => late.run(all),
                None => [0.0; 2],
            },
        }
    }

    /// One sample of each player in, the two microphones out (the left one
    /// first): [`Space::heard`], all of it together.
    #[inline]
    pub fn run(&mut self, x: &[f32]) -> [f32; 2] {
        self.heard(x).all()
    }

    /// Empties it in place: every ring, every filter and the tail, and
    /// every player where it was going.
    pub fn reset(&mut self) {
        for source in &mut self.sources {
            source.ring.clear();
            source.still = usize::MAX;
            source.at = source.to;
            source.walking = false;
            source.lay(&self.lay, &self.images, &self.ears, None);
        }
        for join in self.direct.iter_mut().chain(&mut self.early) {
            join.reset();
        }
        if let Some(late) = &mut self.late {
            late.reset();
        }
        self.tick = 0;
        self.still = 0;
        self.resting = true;
    }

    /// Whether it rests: nothing in it but zeros.
    pub fn quiet(&self) -> bool {
        self.resting
    }
}

crate::restore_copy!(Room, Ear, Image, Lay, Tap, Pole, Join, Shelf);
crate::restore_fields!(Source {
    ring,
    at,
    to,
    taps,
    left,
    walking,
    still
});
crate::restore_fields!(Late {
    reverb,
    gain,
    feed,
    alike,
    same,
    other,
    level,
    decay,
    from
});
crate::restore_fields!(Space {
    room,
    ears,
    images,
    sources,
    lay,
    direct,
    early,
    late,
    tick,
    walk,
    stride,
    still,
    span,
    resting,
    now
});
