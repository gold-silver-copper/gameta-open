//! The body: Counter-Strike: Source's player movement, the same steps in
//! the same order every tick, written from the public description of
//! Valve's `CGameMovement` and CS:S's overrides of it (`PlayerMove`,
//! `FullWalkMove`, `CheckJumpButton`, `Duck`, `TryPlayerMove`, ...): each
//! function below is named after the step it is.
//!
//! Units are Source units ("u"; 1 u = 0.0254 m, as hyper-surf has it) and
//! seconds; y is up where Source has z. One tick is a pure function of the
//! state, the input, the convars and the world: no clock, no globals.
//!
//! This is a kernel: inside it everything is Source's, outside it the game
//! is in metres. Its axes are the game's (right-handed, +Y up), only
//! scaled, and its yaw is `view::Eye`'s; [`metres`] and [`units`] are the
//! one crossing, used where the run, the place and the hook meet it.
//!
//! What CS:S has that this leaves out: water, ladders, moving ground, the
//! walk key and weapon speeds (the knife's 250 is the run speed), damage
//! slowdown. What it adds that CS:S doesn't: auto-bunnyhop as a convar
//! (servers did it with a plugin that let a held jump re-fire).

use glam::{Vec2, Vec3, vec3};

/// Metres in a Source unit.
pub const U2M: f32 = 0.0254;

/// A point, velocity or length of the body's (units) in the game's metres.
pub fn metres(u: Vec3) -> Vec3 {
    u * U2M
}

/// A point, velocity or length of the game's (metres) in the body's units.
pub fn units(m: Vec3) -> Vec3 {
    m / U2M
}

/// The trace stops this far short of a face (`DIST_EPSILON`).
pub const DIST_EPSILON: f32 = 1.0 / 32.0;
/// The angle (radians) under which a sweep toward a face it is clear of
/// counts as along it.
const GRAZE: f32 = 2e-3;
/// How far behind a triangle's face a hull leaving through it may be and
/// not meet the triangle's edge (u).
const SHAVE: f32 = 1.0;
/// A face is ground when its normal's up part is at least this (45.573°).
pub const STANDABLE: f32 = 0.7;
/// Faster than this upward is never on the ground (`NON_JUMP_VELOCITY`).
const NON_JUMP_VELOCITY: f32 = 140.0;
/// `sv_optimizedmovement`: the ground of the last tick stands at the start
/// of this one unless rising faster than this.
const UNGROUND_SPEED: f32 = 250.0;
/// `CategorizePosition`'s probe under the feet.
const GROUND_PROBE: f32 = 2.0;
/// `sv_stepsize`.
pub const STEP_SIZE: f32 = 18.0;
/// `cl_forwardspeed` / `cl_sidespeed`: a held key asks for this much.
const KEY_SPEED: f32 = 450.0;
const MAX_CLIP_PLANES: usize = 5;
const BUMPS: usize = 4;
/// Surf everything (not CS:S): how high a toe is lifted over a ledge met
/// in the air.
const AIR_STEP: f32 = 24.0;
/// `COORD_RESOLUTION`: `StayOnGround` moves the feet only by more than half.
const COORD_RESOLUTION: f32 = 1.0 / 32.0;
/// The hull: 32 × 32 × 62 standing, 45 ducked, feet at the origin.
pub const HULL_MIN: Vec3 = vec3(-16.0, 0.0, -16.0);
pub const HULL_MAX: Vec3 = vec3(16.0, 62.0, 16.0);
pub const DUCK_MAX: Vec3 = vec3(16.0, 45.0, 16.0);
/// Eye heights over the feet, standing and ducked.
pub const EYE: f32 = 64.0;
pub const DUCK_EYE: f32 = 47.0;
/// CS:S lifts (or drops) the origin by half the hulls' difference when the
/// duck changes in the air: the crouch-jump.
const AIR_DUCK_SHIFT: f32 = 0.5 * (HULL_MAX.y - DUCK_MAX.y);
const TIME_TO_DUCK: f32 = 0.4;
const TIME_TO_UNDUCK: f32 = 0.2;
const DUCK_TIME_MS: f32 = 1000.0;
/// A ducked player's keys ask for this share.
const DUCK_SPEED: f32 = 0.34;
const STAMINA_MAX: f32 = 100.0;
const STAMINA_COST_JUMP: f32 = 25.0;
const STAMINA_RECOVER_RATE: f32 = 19.0;
/// The stamina brake is tuned per 1/70 s and raised to the tick's share.
const STAMINA_REFERENCE_FRAME: f32 = 1.0 / 70.0;
/// With bunnyhopping off a jump keeps at most this times the player's
/// own max speed, which CS:S sets to 260 at spawn whatever the weapon:
/// 286 u/s.
const BUNNYJUMP_MAX_SPEED_FACTOR: f32 = 1.1;
const CS_PLAYER_SPEED_RUN: f32 = 260.0;
/// `FixPlayerCrouchStuck` tries this many units up, one at a time.
const CROUCH_STUCK_TRIES: u32 = 36;

/// Ticks a second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tickrate {
    /// CS:S's default: 66.67 (an interval of 15 ms).
    Stock,
    /// Surf and bhop servers': 100.
    Hundred,
}

impl Tickrate {
    pub fn interval(self) -> f32 {
        match self {
            Tickrate::Stock => 0.015,
            Tickrate::Hundred => 0.01,
        }
    }

    pub fn per_second(self) -> f32 {
        1.0 / self.interval()
    }
}

/// The server's movement settings, in Source units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Convars {
    pub gravity: f32,
    pub accelerate: f32,
    pub airaccelerate: f32,
    /// The air wish-speed cap (30): the whole of air-strafing hangs on it.
    pub air_cap: f32,
    pub friction: f32,
    pub stopspeed: f32,
    pub maxspeed: f32,
    /// The player's own top speed: the knife's 250.
    pub run: f32,
    pub maxvelocity: f32,
    /// sqrt(2 · 800 · 57), whatever `sv_gravity` is (CS:S has the 800
    /// written in).
    pub jump_impulse: f32,
    pub stamina: bool,
    pub autobunnyhop: bool,
    pub enablebunnyhopping: bool,
    pub tickrate: Tickrate,
    /// Surf everything: hyper-surf's own additions to CS:S for fractal
    /// terrain (Momentum Mod's slope fix, Quake III's step in the air).
    /// Off is CS:S and nothing else.
    pub surf_everything: bool,
}

impl Convars {
    /// A CS:S surf server: `sv_airaccelerate` 150 at 100 tick, no stamina,
    /// a held jump hops. hyper-surf's default.
    pub const fn surf() -> Convars {
        Convars {
            gravity: 800.0,
            accelerate: 5.0,
            airaccelerate: 150.0,
            air_cap: 30.0,
            friction: 4.0,
            stopspeed: 75.0,
            maxspeed: 320.0,
            run: 250.0,
            maxvelocity: 3500.0,
            jump_impulse: 301.993_38,
            stamina: false,
            autobunnyhop: true,
            enablebunnyhopping: true,
            tickrate: Tickrate::Hundred,
            surf_everything: false,
        }
    }

    /// CS:S as it ships: `sv_accelerate` and `sv_airaccelerate` 10,
    /// `sv_stopspeed` 100, 66.67 tick, stamina, the bunnyhop cap, one jump
    /// a press.
    pub const fn stock() -> Convars {
        Convars {
            accelerate: 10.0,
            airaccelerate: 10.0,
            stopspeed: 100.0,
            stamina: true,
            autobunnyhop: false,
            enablebunnyhopping: false,
            tickrate: Tickrate::Stock,
            ..Convars::surf()
        }
    }

    /// A bhop server: `sv_airaccelerate` 1000 at 100 tick, auto-hop.
    pub const fn bhop() -> Convars {
        Convars {
            airaccelerate: 1000.0,
            ..Convars::surf()
        }
    }

    /// hyper-surf's KZ: quicker on the ground, `sv_airaccelerate` 100,
    /// stamina.
    pub const fn kz() -> Convars {
        Convars {
            accelerate: 6.5,
            airaccelerate: 100.0,
            friction: 5.0,
            stamina: true,
            ..Convars::surf()
        }
    }

    /// hyper-surf's Beginner: gravity 600, a 40 u/s air cap at
    /// `sv_airaccelerate` 30.
    pub const fn beginner() -> Convars {
        Convars {
            gravity: 600.0,
            airaccelerate: 30.0,
            air_cap: 40.0,
            ..Convars::surf()
        }
    }

    /// The presets, by name; the first is the default.
    pub const PRESETS: [(&'static str, Convars); 6] = [
        ("surf", Convars::surf()),
        (
            "surf aa100",
            Convars {
                airaccelerate: 100.0,
                ..Convars::surf()
            },
        ),
        ("css stock", Convars::stock()),
        ("bhop", Convars::bhop()),
        ("kz", Convars::kz()),
        ("beginner", Convars::beginner()),
    ];

    /// Which preset these are (0 if none: the default's name).
    pub fn preset(&self) -> usize {
        // Surf everything is its own switch, whatever the preset.
        let plain = Convars {
            surf_everything: false,
            ..*self
        };
        Convars::PRESETS
            .iter()
            .position(|(_, c)| *c == plain)
            .unwrap_or(0)
    }

    pub fn interval(&self) -> f32 {
        self.tickrate.interval()
    }

    /// The speed the keys may ask for (`CheckParameters`'s max speed).
    fn max_speed(&self) -> f32 {
        self.run.min(self.maxspeed)
    }
}

/// A plane: points with `n . p <= d` are behind it (inside).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    pub n: Vec3,
    pub d: f32,
}

/// A convex solid: its planes, bevels included, and its bounds.
#[derive(Clone, Debug)]
pub struct Brush {
    pub planes: Vec<Plane>,
    pub min: Vec3,
    pub max: Vec3,
    /// A triangle of a mesh: its first two planes are its face, both
    /// ways, and the rest only bound this one piece of the surface.
    pub face: bool,
}

impl Brush {
    /// A convex polygon in x/y (counter-clockwise) extruded along z. A box
    /// is a rectangle; a ramp is a triangle. Its axial planes are its
    /// bevels: with every edge along z or in the x/y plane, they make the
    /// box sweep exact.
    pub fn prism(poly: Vec<Vec2>, z0: f32, z1: f32) -> Brush {
        let mut planes = Vec::new();
        let n = poly.len();
        for i in 0..n {
            let (Some(&a), Some(&b)) = (poly.get(i), poly.get((i + 1) % n)) else {
                continue;
            };
            let e = b - a;
            let nn = Vec3::new(e.y, -e.x, 0.0).normalize_or_zero();
            planes.push(Plane {
                n: nn,
                d: nn.dot(a.extend(0.0)),
            });
        }
        let lo = poly.iter().fold(Vec2::splat(f32::MAX), |m, p| m.min(*p));
        let hi = poly.iter().fold(Vec2::splat(f32::MIN), |m, p| m.max(*p));
        let min = lo.extend(z0.min(z1));
        let max = hi.extend(z0.max(z1));
        for (n, d) in [
            (Vec3::X, max.x),
            (Vec3::NEG_X, -min.x),
            (Vec3::Y, max.y),
            (Vec3::NEG_Y, -min.y),
            (Vec3::Z, max.z),
            (Vec3::NEG_Z, -min.z),
        ] {
            if !planes.iter().any(|p| p.n.dot(n) > 0.9999) {
                planes.push(Plane { n, d });
            }
        }
        Brush {
            planes,
            min,
            max,
            face: false,
        }
    }

    pub fn cuboid(min: Vec3, max: Vec3) -> Brush {
        Brush::prism(
            vec![
                Vec2::new(min.x, min.y),
                Vec2::new(max.x, min.y),
                Vec2::new(max.x, max.y),
                Vec2::new(min.x, max.y),
            ],
            min.z,
            max.z,
        )
    }

    /// A triangle as Source traces a displacement's: its face both ways,
    /// and every separating axis between it and a box (the three axes,
    /// each edge across each axis) as a bevel, so a box swept against it
    /// stops on the true shape of triangle plus box.
    pub fn triangle(a: Vec3, b: Vec3, c: Vec3) -> Option<Brush> {
        let n = (b - a).cross(c - a).normalize_or_zero();
        if n == Vec3::ZERO {
            return None;
        }
        let corners = [a, b, c];
        let mut planes = Vec::with_capacity(26);
        let mut add = |m: Vec3| {
            let m = m.normalize_or_zero();
            if m == Vec3::ZERO || planes.iter().any(|p: &Plane| p.n.dot(m) > 0.9999) {
                return;
            }
            let d = corners.iter().fold(f32::MIN, |d, v| d.max(m.dot(*v)));
            planes.push(Plane { n: m, d });
        };
        add(n);
        add(-n);
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            add(axis);
            add(-axis);
        }
        for (p, q) in [(a, b), (b, c), (c, a)] {
            for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
                let m = (q - p).cross(axis);
                add(m);
                add(-m);
            }
        }
        Some(Brush {
            planes,
            min: a.min(b).min(c),
            max: a.max(b).max(c),
            face: true,
        })
    }
}

/// What a sweep of a hull hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trace {
    /// How far along the move it got, 0..1.
    pub fraction: f32,
    pub end: Vec3,
    /// The face it stopped on (zero if none).
    pub normal: Vec3,
    /// It started inside something.
    pub start_solid: bool,
    /// The whole move was inside something.
    pub all_solid: bool,
}

impl Trace {
    pub fn clear(end: Vec3) -> Trace {
        Trace {
            fraction: 1.0,
            end,
            normal: Vec3::ZERO,
            start_solid: false,
            all_solid: false,
        }
    }

    /// The nearer of two sweeps of one move through different solids; it
    /// started inside something if either did.
    pub fn nearer(self, other: Trace) -> Trace {
        let start_solid = self.start_solid || other.start_solid;
        let best = if other.all_solid || other.fraction < self.fraction {
            other
        } else {
            self
        };
        Trace {
            start_solid,
            ..best
        }
    }

    /// Source's `pm.m_pEnt != NULL`: something was met.
    pub fn hit(&self) -> bool {
        self.fraction < 1.0 || self.start_solid
    }
}

/// Anything a hull can be swept through: the box `mins..maxs` from `a`
/// by `delta`. The move is a displacement, not an end point: an end
/// point is rounded to the position's precision, and a slide along a
/// face would dip into it by that.
pub trait Solid {
    fn trace(&self, a: Vec3, delta: Vec3, mins: Vec3, maxs: Vec3) -> Trace;
}

impl Solid for [Brush] {
    fn trace(&self, a: Vec3, delta: Vec3, mins: Vec3, maxs: Vec3) -> Trace {
        trace_brushes(self.iter(), a, delta, mins, maxs)
    }
}

impl<const N: usize> Solid for [Brush; N] {
    fn trace(&self, a: Vec3, delta: Vec3, mins: Vec3, maxs: Vec3) -> Trace {
        trace_brushes(self.iter(), a, delta, mins, maxs)
    }
}

impl Solid for Vec<Brush> {
    fn trace(&self, a: Vec3, delta: Vec3, mins: Vec3, maxs: Vec3) -> Trace {
        trace_brushes(self.iter(), a, delta, mins, maxs)
    }
}

/// Sweeps the box `mins..maxs` from `a` by `delta` through `brushes`.
pub fn trace_brushes<'a>(
    brushes: impl Iterator<Item = &'a Brush>,
    a: Vec3,
    delta: Vec3,
    mins: Vec3,
    maxs: Vec3,
) -> Trace {
    let b = a + delta;
    let mut t = Trace::clear(b);
    let lo = a.min(b) + mins - Vec3::ONE;
    let hi = a.max(b) + maxs + Vec3::ONE;
    for br in brushes {
        if br.max.cmplt(lo).any() || br.min.cmpgt(hi).any() {
            continue;
        }
        clip_box_to_brush(br, a, delta, mins, maxs, &mut t);
        if t.all_solid {
            break;
        }
    }
    if t.start_solid {
        t.fraction = t.fraction.min(if t.all_solid { 0.0 } else { t.fraction });
    }
    t.end = a + delta * t.fraction;
    t
}

/// `CM_ClipBoxToBrush`: each plane pushed out by the box's corner that
/// reaches furthest into it, the segment clipped against them all.
fn clip_box_to_brush(br: &Brush, a: Vec3, delta: Vec3, mins: Vec3, maxs: Vec3, t: &mut Trace) {
    let mut enter = -1.0f32;
    let mut leave = 1.0f32;
    let mut clip = Vec3::ZERO;
    // Where the hull truly crosses the plane it crosses last: that plane
    // is the one it meets.
    let mut met = -1.0f32;
    let mut shallow: Option<(Vec3, f32, f32)> = None;
    // The triangle's face, met from in front: its normal, and how far off
    // it the hull starts and how fast it closes.
    let mut front: Option<(Vec3, f32, f32)> = None;
    let mut start_out = false;
    let mut end_out = false;
    let slack = 32.0 * f32::EPSILON * delta.length();
    let graze = GRAZE * delta.length();
    for (k, p) in br.planes.iter().enumerate() {
        let ofs = vec3(
            if p.n.x < 0.0 { maxs.x } else { mins.x },
            if p.n.y < 0.0 { maxs.y } else { mins.y },
            if p.n.z < 0.0 { maxs.z } else { mins.z },
        );
        let dist = p.d - ofs.dot(p.n);
        // Relative to the start, so a move far out keeps its precision.
        let d1 = a.dot(p.n) - dist;
        let toward = delta.dot(p.n);
        let d2 = d1 + toward;
        // A hull a hair behind a triangle's face and rising out through
        // it does not meet that triangle: all it could touch is the edge
        // of a facet it is already leaving, shaved by less than `SHAVE`.
        // A surface of small facets has such edges everywhere (each tilts
        // a little from the last), and met as walls they stop a ride dead;
        // a face that truly stands in the way is met from in front.
        if br.face && k < 2 && d1 <= 0.0 && d1 > -SHAVE {
            // (Rising, or level with it to within the rounding of the
            // move's length: a velocity clipped to a face still leans into
            // the next facet of the same face by its last bit, and held to
            // be going deeper it was stopped there, three facets in a row,
            // and the ride with it.)
            if toward >= -slack {
                return;
            }
            // And one going deeper is held by the face it is a hair
            // behind, as if it stood on it: it may slide along it or rise
            // out, never sink through.
            shallow = Some((p.n, d1, toward));
        }
        if d2 > 0.0 {
            end_out = true;
        }
        if d1 > 0.0 {
            start_out = true;
        }
        // Wholly in front of this plane: no hit on the brush. A sweep
        // along the face passes it, with the rounding of the move's
        // length as slack (Source compares exactly, and a slide that
        // rounds toward the face stops dead: the ramp bug).
        // A sweep that only grazes toward it (under `GRAZE` radians) and
        // ends still clear passes too: a box resting on several facets of
        // one face, which rounding tilts a hair apart, slides over them
        // all rather than being clipped into the crease between two.
        if d1 > 0.0
            && (d2 >= DIST_EPSILON
                || toward >= -slack
                || (toward >= -graze && d2 >= DIST_EPSILON * 0.25))
        {
            return;
        }
        if d1 <= 0.0 && d2 <= 0.0 {
            continue;
        }
        if d1 > d2 {
            if br.face && k < 2 && d1 > 0.0 {
                front = Some((p.n, d1, toward));
            }
            // Entering: the sweep stops a skin short of the plane, but
            // which plane it met is the one truly crossed last. Measured
            // with the skin off both, a hull within the skin of a face and
            // sliding onto it from beside (every seam of a mesh) would be
            // told it met the triangle's edge, a wall across its path.
            let f = ((d1 - DIST_EPSILON) / (d1 - d2)).max(0.0);
            enter = enter.max(f);
            let crossed = d1 / (d1 - d2);
            if crossed > met {
                met = crossed;
                clip = p.n;
            }
        } else {
            let f = ((d1 + DIST_EPSILON) / (d1 - d2)).min(1.0);
            if f < leave {
                leave = f;
            }
        }
    }
    if let Some((n, d1, toward)) = shallow {
        // Where it comes over the triangle (at once, if it starts over
        // it), still within the hair: the face stops it there.
        let at = if start_out { enter.max(0.0) } else { 0.0 };
        let over = !start_out || (enter < leave && enter > -1.0);
        if over && d1 + toward * at > -SHAVE {
            if at < t.fraction {
                t.fraction = at;
                t.normal = n;
            }
            return;
        }
    }
    if !start_out {
        t.start_solid = true;
        if !end_out {
            t.all_solid = true;
            t.fraction = 0.0;
        }
        return;
    }
    if enter < leave && enter > -1.0 && enter < t.fraction {
        t.fraction = enter.max(0.0);
        // A hull that came at the triangle from in front of its face and
        // is within a hair of that face where it meets the triangle met the
        // face, whichever plane it crossed last. A hull lying in the skin
        // of a face meets several of its facets at once, at no distance,
        // and the last plane crossed is then often a facet's edge: a wall
        // across the ride, or level ground under a face too steep to stand
        // on.
        t.normal = match front {
            Some((n, d1, toward)) if d1 + toward * t.fraction > -SHAVE => n,
            _ => clip,
        };
    }
}

/// What the player asks for this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intent {
    /// Radians, as `view::Eye`'s: 0 looks along -z, positive turns right
    /// (toward +x).
    pub yaw: f32,
    /// -1..1: back/forward.
    pub fwd: f32,
    /// -1..1: left/right.
    pub side: f32,
    pub jump: bool,
    pub duck: bool,
    /// The look's pitch, radians up (the body ignores it; the hook aims
    /// with it).
    pub pitch: f32,
    /// Throw the hook, and let it go: each for one tick.
    pub throw: bool,
    pub let_go: bool,
}

/// The flat forward and right of a yaw: the eye's (`view::Eye`), level.
pub fn basis(yaw: f32) -> (Vec3, Vec3) {
    let eye = view::Eye {
        yaw,
        ..view::Eye::default()
    };
    (eye.forward(), eye.right())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    /// The origin: the hull's bottom centre.
    pub pos: Vec3,
    pub vel: Vec3,
    /// The ground's normal, if standing on some.
    pub ground: Option<Vec3>,
    /// The last face too steep to stand on that a move this tick met.
    pub surf: Option<Vec3>,
    /// `FL_DUCKING`: the ducked hull.
    pub ducked: bool,
    /// The duck (or unduck) is under way.
    pub ducking: bool,
    /// `m_flDucktime`, counting down from 1000 ms.
    pub duck_ms: f32,
    /// The eye's height over the origin.
    pub eye: f32,
    pub surface_friction: f32,
    /// `m_flStamina`, ms.
    pub stamina_ms: f32,
    /// `m_flFallVelocity`.
    pub fall: f32,
    /// Last tick's buttons (`m_nOldButtons`).
    pub old_jump: bool,
    pub old_duck: bool,
    /// Surf everything, for this tick: the gravity and the tick's length
    /// its slope fix needs (none: CS:S alone).
    pub assist: Option<(f32, f32)>,
}

/// What a tick did that the music may hear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// Left the ground with a jump.
    Jump,
    /// Came down onto ground; `speed` horizontal, `fall` the downward
    /// speed it hit with.
    Land { speed: f32, fall: f32 },
}

impl Body {
    pub fn at(pos: Vec3) -> Body {
        Body {
            pos,
            vel: Vec3::ZERO,
            ground: None,
            surf: None,
            ducked: false,
            ducking: false,
            duck_ms: 0.0,
            eye: EYE,
            surface_friction: 1.0,
            stamina_ms: 0.0,
            fall: 0.0,
            old_jump: false,
            old_duck: false,
            assist: None,
        }
    }

    pub fn hspeed(&self) -> f32 {
        Vec2::new(self.vel.x, self.vel.z).length()
    }

    pub fn mins(&self) -> Vec3 {
        HULL_MIN
    }

    pub fn maxs(&self) -> Vec3 {
        if self.ducked { DUCK_MAX } else { HULL_MAX }
    }

    fn trace<W: Solid + ?Sized>(&self, w: &W, a: Vec3, delta: Vec3) -> Trace {
        w.trace(a, delta, self.mins(), self.maxs())
    }

    /// `PlayerMove`, then `FinishMove`. Returns at most one event.
    pub fn step<W: Solid + ?Sized>(&mut self, w: &W, i: Intent, cv: &Convars) -> Option<Event> {
        let dt = cv.interval();
        self.surf = None;
        self.assist = cv.surf_everything.then_some((cv.gravity, dt));
        // CheckParameters: the keys, clamped to the max speed.
        let (mut fmove, mut smove) = (
            i.fwd.clamp(-1.0, 1.0) * KEY_SPEED,
            i.side.clamp(-1.0, 1.0) * KEY_SPEED,
        );
        let max = cv.max_speed();
        let spd = fmove * fmove + smove * smove;
        if spd != 0.0 && spd > max * max {
            let ratio = max / spd.sqrt();
            fmove *= ratio;
            smove *= ratio;
        }
        self.reduce_timers(dt, cv);
        if self.vel.y > UNGROUND_SPEED {
            self.ground = None;
        }
        let airborne = self.ground.is_none();
        if airborne {
            self.fall = -self.vel.y;
        }
        // HandleDuckingSpeedCrop (CS:S's: holding duck, ducking or ducked,
        // on the ground or not), then Duck.
        if i.duck || self.ducking || self.ducked {
            fmove *= DUCK_SPEED;
            smove *= DUCK_SPEED;
        }
        self.duck(w, i.duck, dt);
        let jumped = self.full_walk_move(w, i, fmove, smove, cv);
        // FinishMove.
        self.old_jump = i.jump;
        self.old_duck = i.duck;
        if jumped {
            Some(Event::Jump)
        } else if airborne && self.ground.is_some() {
            let fall = self.fall;
            self.fall = 0.0;
            Some(Event::Land {
                speed: self.hspeed(),
                fall,
            })
        } else {
            None
        }
    }

    /// `ReduceTimers`: the duck timer and stamina count down in ms.
    fn reduce_timers(&mut self, dt: f32, cv: &Convars) {
        let ms = 1000.0 * dt;
        self.duck_ms = (self.duck_ms - ms).max(0.0);
        if cv.stamina {
            self.stamina_ms = (self.stamina_ms - ms).max(0.0);
        } else {
            self.stamina_ms = 0.0;
        }
    }

    /// `FullWalkMove` (no water). Returns whether it jumped.
    fn full_walk_move<W: Solid + ?Sized>(
        &mut self,
        w: &W,
        i: Intent,
        fmove: f32,
        smove: f32,
        cv: &Convars,
    ) -> bool {
        let dt = cv.interval();
        self.start_gravity(dt, cv);
        let jumped = i.jump && self.check_jump_button(dt, cv);
        if self.ground.is_some() {
            self.vel.y = 0.0;
            self.friction(dt, cv);
        }
        self.check_velocity(cv);
        let (wishdir, wishspeed) = wish(i.yaw, fmove, smove, cv.max_speed());
        if self.ground.is_some() {
            self.walk_move(w, wishdir, wishspeed, dt, cv);
        } else {
            self.air_move(w, wishdir, wishspeed, dt, cv);
        }
        self.categorize_position(w);
        self.check_velocity(cv);
        self.finish_gravity(dt, cv);
        if self.ground.is_some() {
            self.vel.y = 0.0;
        }
        jumped
    }

    fn start_gravity(&mut self, dt: f32, cv: &Convars) {
        self.vel.y -= cv.gravity * 0.5 * dt;
        self.check_velocity(cv);
    }

    fn finish_gravity(&mut self, dt: f32, cv: &Convars) {
        self.vel.y -= cv.gravity * dt * 0.5;
        self.check_velocity(cv);
    }

    /// `CheckVelocity`: each axis held to `sv_maxvelocity`.
    fn check_velocity(&mut self, cv: &Convars) {
        let v = self.vel.to_array().map(|c| {
            if c.is_nan() {
                0.0
            } else {
                c.clamp(-cv.maxvelocity, cv.maxvelocity)
            }
        });
        self.vel = Vec3::from_array(v);
    }

    /// `CheckJumpButton` with CS:S's stamina and bunnyhop cap.
    fn check_jump_button(&mut self, dt: f32, cv: &Convars) -> bool {
        if self.ground.is_none() {
            return false;
        }
        // Don't pogo stick: one jump a press, unless the server auto-hops.
        if self.old_jump && !cv.autobunnyhop {
            return false;
        }
        // In the middle of unducking: no jump.
        if self.ducking && self.ducked {
            return false;
        }
        if !cv.enablebunnyhopping {
            // PreventBunnyJumping.
            let top = BUNNYJUMP_MAX_SPEED_FACTOR * CS_PLAYER_SPEED_RUN;
            let spd = self.vel.length();
            if top > 0.0 && spd > top {
                self.vel *= top / spd;
            }
        }
        self.ground = None;
        // Ducking or ducked, the impulse replaces the vertical speed;
        // standing, it adds to it (to the half tick `StartGravity` took).
        if self.ducking || self.ducked {
            self.vel.y = cv.jump_impulse;
        } else {
            self.vel.y += cv.jump_impulse;
        }
        if cv.stamina {
            if self.stamina_ms > 0.0 {
                let ratio =
                    (STAMINA_MAX - (self.stamina_ms / 1000.0) * STAMINA_RECOVER_RATE) / STAMINA_MAX;
                self.vel.y *= ratio;
            }
            self.stamina_ms = (STAMINA_COST_JUMP / STAMINA_RECOVER_RATE) * 1000.0;
        }
        self.finish_gravity(dt, cv);
        true
    }

    /// `Friction`: on the ground, `sv_friction` with `sv_stopspeed` as
    /// the least speed it bleeds from.
    fn friction(&mut self, dt: f32, cv: &Convars) {
        let speed = self.vel.length();
        if speed < 0.1 {
            return;
        }
        let mut drop = 0.0;
        if self.ground.is_some() {
            let friction = cv.friction * self.surface_friction;
            let control = if speed < cv.stopspeed {
                cv.stopspeed
            } else {
                speed
            };
            drop += control * friction * dt;
        }
        let newspeed = (speed - drop).max(0.0);
        if newspeed != speed {
            self.vel *= newspeed / speed;
        }
    }

    /// `Accelerate`: the increment is accel · dt · wishspeed, capped at
    /// what is missing along `wishdir`.
    fn accelerate(&mut self, wishdir: Vec3, wishspeed: f32, accel: f32, dt: f32) {
        let current = self.vel.dot(wishdir);
        let add = wishspeed - current;
        if add <= 0.0 {
            return;
        }
        let a = (accel * dt * wishspeed * self.surface_friction).min(add);
        self.vel += wishdir * a;
    }

    /// `AirAccelerate`: the target is capped at the air wish speed, the
    /// increment is not. That asymmetry is air-strafing.
    fn air_accelerate(&mut self, wishdir: Vec3, wishspeed: f32, dt: f32, cv: &Convars) {
        let wishspd = wishspeed.min(cv.air_cap);
        let current = self.vel.dot(wishdir);
        let add = wishspd - current;
        if add <= 0.0 {
            return;
        }
        let a = (cv.airaccelerate * wishspeed * dt * self.surface_friction).min(add);
        self.vel += wishdir * a;
    }

    /// `WalkMove` with CS:S's stamina brake.
    fn walk_move<W: Solid + ?Sized>(
        &mut self,
        w: &W,
        wishdir: Vec3,
        wishspeed: f32,
        dt: f32,
        cv: &Convars,
    ) {
        if cv.stamina && self.stamina_ms > 0.0 {
            let ratio =
                (STAMINA_MAX - (self.stamina_ms / 1000.0) * STAMINA_RECOVER_RATE) / STAMINA_MAX;
            let ratio = ratio.max(0.0).powf(dt / STAMINA_REFERENCE_FRAME);
            self.vel.x *= ratio;
            self.vel.z *= ratio;
        }
        self.vel.y = 0.0;
        self.accelerate(wishdir, wishspeed, cv.accelerate, dt);
        self.vel.y = 0.0;
        let spd = self.vel.length();
        if spd < 1.0 {
            self.vel = Vec3::ZERO;
            return;
        }
        let pm = self.trace(w, self.pos, vec3(self.vel.x * dt, 0.0, self.vel.z * dt));
        if pm.fraction == 1.0 {
            self.pos = pm.end;
            self.stay_on_ground(w);
            return;
        }
        self.step_move(w, dt);
        self.stay_on_ground(w);
    }

    /// `StepMove`: the move as it is, and the move from `sv_stepsize` up
    /// and then back down; the one that went further across wins.
    fn step_move<W: Solid + ?Sized>(&mut self, w: &W, dt: f32) {
        let (pos, vel) = (self.pos, self.vel);
        self.try_player_move(w, dt);
        let (down_pos, down_vel) = (self.pos, self.vel);
        self.pos = pos;
        self.vel = vel;
        let up = self.trace(w, self.pos, Vec3::Y * (STEP_SIZE + DIST_EPSILON));
        if !up.start_solid && !up.all_solid {
            self.pos = up.end;
        }
        self.try_player_move(w, dt);
        let down = self.trace(w, self.pos, Vec3::NEG_Y * (STEP_SIZE + DIST_EPSILON));
        if down.normal.y < STANDABLE {
            self.pos = down_pos;
            self.vel = down_vel;
            return;
        }
        if !down.start_solid && !down.all_solid {
            self.pos = down.end;
        }
        let across = |p: Vec3| Vec2::new(p.x - pos.x, p.z - pos.z).length_squared();
        if across(down_pos) > across(self.pos) {
            self.pos = down_pos;
            self.vel = down_vel;
        } else {
            self.vel.y = down_vel.y;
        }
    }

    /// `StayOnGround`: keep the feet on a slope walked down.
    fn stay_on_ground<W: Solid + ?Sized>(&mut self, w: &W) {
        let up = self.trace(w, self.pos, Vec3::Y * 2.0);
        let start = up.end;
        let t = self.trace(w, start, Vec3::NEG_Y * (start.y - self.pos.y + STEP_SIZE));
        if t.fraction > 0.0 && t.fraction < 1.0 && !t.start_solid && t.normal.y >= STANDABLE {
            let delta = (self.pos.y - t.end.y).abs();
            if delta > 0.5 * COORD_RESOLUTION {
                self.pos = t.end;
            }
        }
    }

    /// `AirMove`.
    fn air_move<W: Solid + ?Sized>(
        &mut self,
        w: &W,
        wishdir: Vec3,
        wishspeed: f32,
        dt: f32,
        cv: &Convars,
    ) {
        self.air_accelerate(wishdir, wishspeed, dt, cv);
        let (start, velocity) = (self.pos, self.vel);
        let first = self.try_player_move(w, dt);
        // Surf everything: a wall met in the air (not a slope, which is
        // slid along, and not a ceiling) may be a ledge a toe caught.
        if self.assist.is_some()
            && let Some(n) = first
            && n.y < STANDABLE
            && n.y > -0.1
        {
            self.air_step(w, start, velocity, dt);
        }
    }

    /// The step in the air (Quake III's, not CS:S): the slide from `start`
    /// was blocked by a low wall. Unless still rising with no ground under
    /// it, the move is tried again from up to `AIR_STEP` up and brought
    /// back down by the height gained onto ground that can be stood on;
    /// it is taken only if it got further across than the slide did.
    fn air_step<W: Solid + ?Sized>(&mut self, w: &W, start: Vec3, velocity: Vec3, dt: f32) {
        let (slide_pos, slide_vel, slide_surf) = (self.pos, self.vel, self.surf);
        let step = AIR_STEP + DIST_EPSILON;
        if velocity.y > 0.0 {
            let below = self.trace(w, start, Vec3::NEG_Y * step);
            if !(below.hit() && below.normal.y >= STANDABLE) {
                return;
            }
        }
        let up = self.trace(w, start, Vec3::Y * step);
        if up.start_solid {
            return;
        }
        let gained = up.end.y - start.y;
        self.pos = up.end;
        self.vel = velocity;
        self.try_player_move(w, dt);
        let down = self.trace(w, self.pos, Vec3::NEG_Y * gained);
        let across = |p: Vec3| Vec2::new(p.x - start.x, p.z - start.z).length_squared();
        if down.start_solid
            || down.fraction >= 1.0
            || down.normal.y < STANDABLE
            || across(down.end) <= across(slide_pos) + 1e-8
        {
            (self.pos, self.vel, self.surf) = (slide_pos, slide_vel, slide_surf);
            return;
        }
        self.pos = down.end;
        // The slide's own fall: CategorizePosition lands it next.
        self.vel.y = slide_vel.y;
    }

    /// Whether the hull at `p` is in something.
    fn in_solid<W: Solid + ?Sized>(&self, w: &W, p: Vec3) -> bool {
        let t = self.trace(w, p, Vec3::ZERO);
        t.start_solid || t.fraction != 1.0
    }

    /// `TryPlayerMove`: up to four bumps, each clipping the velocity
    /// against the faces met so far. Returns the first face met.
    fn try_player_move<W: Solid + ?Sized>(&mut self, w: &W, dt: f32) -> Option<Vec3> {
        let primal = self.vel;
        let mut original = self.vel;
        let mut planes = [Vec3::ZERO; MAX_CLIP_PLANES];
        let mut numplanes = 0usize;
        let mut time_left = dt;
        let mut all_fraction = 0.0;
        let mut first = None;
        for _ in 0..BUMPS {
            if self.vel.length() == 0.0 {
                break;
            }
            let pm = self.trace(w, self.pos, self.vel * time_left);
            all_fraction += pm.fraction;
            if pm.all_solid {
                self.vel = Vec3::ZERO;
                return first;
            }
            if pm.fraction > 0.0 {
                if pm.fraction == 1.0 && self.in_solid(w, pm.end) {
                    self.vel = Vec3::ZERO;
                    break;
                }
                self.pos = pm.end;
                original = self.vel;
                numplanes = 0;
            }
            if pm.fraction == 1.0 {
                break;
            }
            first.get_or_insert(pm.normal);
            if pm.normal.y > 0.0 && pm.normal.y < STANDABLE {
                self.surf = Some(pm.normal);
            }
            time_left -= time_left * pm.fraction;
            let Some(slot) = planes.get_mut(numplanes) else {
                self.vel = Vec3::ZERO;
                break;
            };
            *slot = pm.normal;
            numplanes += 1;
            let met = planes.get(..numplanes).unwrap_or(&[]);
            if numplanes == 1 && self.ground.is_none() {
                // The first face met in the air, with overbounce 1
                // (`sv_bounce` 0): clipped once.
                let mut v = original;
                for p in met {
                    v = clip_velocity(original, *p, 1.0);
                }
                self.vel = v;
                original = v;
            } else {
                let mut along = None;
                for (i, pi) in met.iter().enumerate() {
                    let v = clip_velocity(original, *pi, 1.0);
                    if met
                        .iter()
                        .enumerate()
                        .all(|(j, pj)| j == i || v.dot(*pj) >= 0.0)
                    {
                        along = Some(v);
                        break;
                    }
                }
                match along {
                    Some(v) => self.vel = v,
                    None => {
                        // Along the crease of two faces, or stopped dead.
                        let [p0, p1, ..] = planes;
                        if numplanes != 2 {
                            self.vel = Vec3::ZERO;
                            break;
                        }
                        let dir = p0.cross(p1).normalize_or_zero();
                        self.vel = dir * dir.dot(self.vel);
                    }
                }
                if self.vel.dot(primal) <= 0.0 {
                    self.vel = Vec3::ZERO;
                    break;
                }
            }
        }
        if all_fraction == 0.0 {
            self.vel = Vec3::ZERO;
        }
        first
    }

    /// `CategorizePosition`: the 2 u probe, then the four quarter hulls;
    /// ground is a face with up ≥ 0.7. Rising slowly with nothing under
    /// you, `surfaceFriction` drops to 0.25 (it scales the next tick's air
    /// acceleration).
    fn categorize_position<W: Solid + ?Sized>(&mut self, w: &W) {
        self.surface_friction = 1.0;
        let point = Vec3::NEG_Y * GROUND_PROBE;
        if self.vel.y > NON_JUMP_VELOCITY {
            self.ground = None;
            return;
        }
        let mut pm = self.trace(w, self.pos, point);
        if !pm.hit() || pm.normal.y < STANDABLE {
            pm = self.touch_ground_in_quadrants(w, point);
        }
        if !pm.hit() || pm.normal.y < STANDABLE {
            self.ground = None;
            if pm.hit() && pm.normal.y > 0.0 {
                self.surf = Some(pm.normal);
            }
            if self.vel.y > 0.0 {
                self.surface_friction = 0.25;
            }
        } else if let (Some((gravity, dt)), None) = (self.assist, self.ground) {
            // Surf everything: Momentum Mod's slope fix. Landing, the
            // velocity the next tick would have (half its gravity taken) is
            // clipped to the ground: if that is faster across, it is the
            // landing's (a downhill landing keeps and gains its speed);
            // and if it would still climb faster than a jump, this is a
            // ramp being left, not ground.
            let next = self.vel - Vec3::Y * (gravity * 0.5 * dt);
            let clipped = clip_velocity(next, pm.normal, 1.0);
            if clipped.y <= NON_JUMP_VELOCITY {
                let flat = |v: Vec3| v.x * v.x + v.z * v.z;
                if flat(clipped) > flat(self.vel) {
                    self.vel = clipped;
                }
                self.ground = Some(pm.normal);
                self.vel.y = 0.0;
            } else {
                self.ground = None;
            }
        } else {
            // SetGroundEntity.
            self.ground = Some(pm.normal);
            self.vel.y = 0.0;
        }
    }

    /// `TryTouchGroundInQuadrants`: the probe again with each quarter of
    /// the hull, the first that finds ground.
    fn touch_ground_in_quadrants<W: Solid + ?Sized>(&self, w: &W, delta: Vec3) -> Trace {
        let (lo, hi) = (self.mins(), self.maxs());
        let quarters = [
            (lo, vec3(hi.x.min(0.0), hi.y, hi.z.min(0.0))),
            (vec3(lo.x.max(0.0), lo.y, lo.z.max(0.0)), hi),
            (
                vec3(lo.x, lo.y, lo.z.max(0.0)),
                vec3(hi.x.min(0.0), hi.y, hi.z),
            ),
            (
                vec3(lo.x.max(0.0), lo.y, lo.z),
                vec3(hi.x, hi.y, hi.z.min(0.0)),
            ),
        ];
        let mut last = Trace::clear(self.pos + delta);
        for (mins, maxs) in quarters {
            let pm = w.trace(self.pos, delta, mins, maxs);
            if pm.hit() && pm.normal.y >= STANDABLE {
                return pm;
            }
            last = pm;
        }
        last
    }

    /// CS:S's `Duck`: on the ground the hull shrinks over 0.4 s and grows
    /// back over 0.2 s; in the air both are at once, the origin moving by
    /// half the hulls' difference.
    fn duck<W: Solid + ?Sized>(&mut self, w: &W, held: bool, _dt: f32) {
        let pressed = held && !self.old_duck;
        let released = !held && self.old_duck;
        let in_air = self.ground.is_none();
        if !(held || self.ducking || self.ducked) {
            return;
        }
        if held {
            if pressed && !self.ducked {
                self.duck_ms = DUCK_TIME_MS;
                self.ducking = true;
            }
            if self.ducking {
                let s = (DUCK_TIME_MS - self.duck_ms).max(0.0) * 0.001;
                if s > TIME_TO_DUCK || self.ducked || in_air {
                    self.finish_duck(w);
                } else {
                    self.set_ducked_eye(simple_spline(s / TIME_TO_DUCK));
                }
            }
            return;
        }
        if released {
            if self.ducked {
                self.duck_ms = DUCK_TIME_MS;
            } else if self.ducking {
                // Let go half way down: come back up from as far as it got.
                let elapsed = DUCK_TIME_MS - self.duck_ms;
                let frac = elapsed / (1000.0 * TIME_TO_DUCK);
                self.duck_ms = DUCK_TIME_MS - 1000.0 * TIME_TO_UNDUCK * (1.0 - frac);
            }
        }
        if self.can_unduck(w) {
            let s = (DUCK_TIME_MS - self.duck_ms).max(0.0) * 0.001;
            if s > TIME_TO_UNDUCK || in_air {
                self.finish_unduck(w);
            } else {
                self.set_ducked_eye(simple_spline(1.0 - s / TIME_TO_UNDUCK));
                self.ducking = true;
            }
        } else if self.duck_ms != DUCK_TIME_MS {
            // Under something: stay ducked until there is room.
            self.set_ducked_eye(1.0);
            self.duck_ms = DUCK_TIME_MS;
            self.ducked = true;
            self.ducking = false;
        }
    }

    fn set_ducked_eye(&mut self, frac: f32) {
        self.eye = DUCK_EYE * frac + EYE * (1.0 - frac);
    }

    /// `CanUnduck`: room for the standing hull (in the air, with the
    /// origin dropped back).
    fn can_unduck<W: Solid + ?Sized>(&self, w: &W) -> bool {
        let to = if self.ground.is_some() {
            Vec3::ZERO
        } else {
            Vec3::NEG_Y * AIR_DUCK_SHIFT
        };
        let t = w.trace(self.pos, to, HULL_MIN, HULL_MAX);
        !(t.start_solid || t.fraction != 1.0)
    }

    fn finish_unduck<W: Solid + ?Sized>(&mut self, w: &W) {
        if self.ground.is_none() {
            self.pos -= Vec3::Y * AIR_DUCK_SHIFT;
        }
        self.ducked = false;
        self.ducking = false;
        self.eye = EYE;
        self.duck_ms = 0.0;
        self.categorize_position(w);
    }

    fn finish_duck<W: Solid + ?Sized>(&mut self, w: &W) {
        if !self.ducked {
            self.ducked = true;
            self.ducking = false;
            self.eye = DUCK_EYE;
            if self.ground.is_none() {
                self.pos += Vec3::Y * AIR_DUCK_SHIFT;
            }
        } else {
            self.ducking = false;
            self.eye = DUCK_EYE;
        }
        self.fix_crouch_stuck(w);
        self.categorize_position(w);
    }

    /// `FixPlayerCrouchStuck`: up a unit at a time out of whatever the
    /// hull is in, or back where it was.
    fn fix_crouch_stuck<W: Solid + ?Sized>(&mut self, w: &W) {
        let stuck = |p: Vec3| self.trace(w, p, Vec3::ZERO).start_solid;
        if !stuck(self.pos) {
            return;
        }
        let start = self.pos;
        for k in 1..=CROUCH_STUCK_TRIES {
            let p = start + Vec3::Y * k as f32;
            if !stuck(p) {
                self.pos = p;
                return;
            }
        }
    }
}

/// The wish direction and speed of `WalkMove` / `AirMove`: the keys
/// along the flat forward and right, capped at the max speed.
fn wish(yaw: f32, fmove: f32, smove: f32, max: f32) -> (Vec3, f32) {
    let (f, r) = basis(yaw);
    let wishvel = f * fmove + r * smove;
    let speed = wishvel.length();
    if speed == 0.0 {
        return (Vec3::ZERO, 0.0);
    }
    (wishvel / speed, speed.min(max))
}

/// `ClipVelocity`: the velocity's part into the face taken out (times the
/// overbounce), once more if rounding left any.
pub fn clip_velocity(v: Vec3, n: Vec3, overbounce: f32) -> Vec3 {
    let backoff = v.dot(n) * overbounce;
    let out = v - n * backoff;
    let adjust = out.dot(n);
    if adjust < 0.0 { out - n * adjust } else { out }
}

/// `SimpleSpline`: ease in, ease out.
fn simple_spline(x: f32) -> f32 {
    let x2 = x * x;
    3.0 * x2 - 2.0 * x2 * x
}

/// The ticks, of the first `ticks`, at which a held jump takes off from an
/// endless floor under these convars (auto-hop on).
fn flat_takeoffs(cv: &Convars, ticks: u32) -> impl Iterator<Item = u32> {
    let floor = [Brush::cuboid(vec3(-1e5, -64.0, -1e5), vec3(1e5, 0.0, 1e5))];
    let cv = Convars {
        autobunnyhop: true,
        stamina: false,
        ..*cv
    };
    let mut b = Body::at(vec3(0.0, DIST_EPSILON, 0.0));
    b.ground = Some(Vec3::Y);
    let jump = Intent {
        jump: true,
        ..Intent::default()
    };
    (0..ticks).filter(move |_| b.step(&floor, jump, &cv) == Some(Event::Jump))
}

/// The mean ticks from one take-off to the next over many held-jump hops
/// on an endless floor: what the music's tempo is derived from. (A hop
/// that ends within the ground probe of the floor starts the next from
/// there, so the hops are not all one length: `flat_hop_ticks` or a tick
/// more.)
pub fn flat_hop_period(cv: &Convars) -> f32 {
    const HOPS: u16 = 120;
    let mut takeoffs = flat_takeoffs(cv, 40_000);
    match (takeoffs.next(), takeoffs.nth(usize::from(HOPS) - 1)) {
        (Some(first), Some(last)) => (last - first) as f32 / f32::from(HOPS),
        (None, _) | (_, None) => 0.0,
    }
}

/// A held-jump hop on an endless floor under these convars (auto-hop on):
/// ticks from one take-off to the next. The tempo is derived from it.
pub fn flat_hop_ticks(cv: &Convars) -> u32 {
    let mut takeoffs = flat_takeoffs(cv, 2000);
    match (takeoffs.next(), takeoffs.next()) {
        (Some(first), Some(next)) => next - first,
        (None, _) | (_, None) => 0,
    }
}

/// A scripted surfer for the meshed world (its tests, and `measure`): set
/// on a face, it holds its view along the face's level line and the
/// strafe key into the face, as a rider does.
pub mod surfer {
    use super::*;

    /// A face's level line: across its normal, flat.
    pub fn level(n: Vec3) -> Vec3 {
        vec3(-n.z, 0.0, n.x).normalize_or_zero()
    }

    /// Where the hull's feet are with the hull `gap` units off a face
    /// through `p` whose normal is `n`.
    pub fn off(p: Vec3, n: Vec3, gap: f32) -> Vec3 {
        p + n * (16.0 * (n.x.abs() + n.z.abs()) + gap)
    }

    /// What the surfer presses on `face` going at `vel`: the view along
    /// the face's level line the way it goes, the strafe key into it.
    pub fn steer(face: Vec3, vel: Vec3) -> Intent {
        let mut along = level(face);
        if along.dot(vel) < 0.0 {
            along = -along;
        }
        let yaw = view::Eye::looking(Vec3::ZERO, along).yaw;
        let (_, right) = basis(yaw);
        Intent {
            yaw,
            side: if right.dot(-face) > 0.0 { 1.0 } else { -1.0 },
            ..Intent::default()
        }
    }

    #[derive(Clone, Copy, Debug)]
    pub struct Ride {
        /// Ticks ridden, and those of them on a face.
        pub ticks: u32,
        pub on: u32,
        /// The speed along the level line of the face under it (not the
        /// whole speed, which falling adds to): the least it fell to on
        /// the face, and the last.
        pub least: f32,
        pub end: f32,
        /// It came to stand on ground (the ride ends there).
        pub stood: bool,
    }

    /// Rides from `at`, off a face whose normal is `n`, at `speed` along
    /// its level line (`dir` 1 or -1: which way), for `most` ticks.
    pub fn ride<W: Solid + ?Sized>(
        w: &W,
        cv: &Convars,
        at: Vec3,
        n: Vec3,
        dir: f32,
        speed: f32,
        most: u32,
    ) -> Ride {
        let mut b = Body::at(at);
        b.vel = level(n) * dir * speed;
        let mut face = n;
        let mut r = Ride {
            ticks: 0,
            on: 0,
            least: speed,
            end: speed,
            stood: false,
        };
        for _ in 0..most {
            b.step(w, steer(face, b.vel), cv);
            if b.ground.is_some() {
                r.stood = true;
                break;
            }
            r.ticks += 1;
            if let Some(m) = b.surf {
                face = m;
                r.on += 1;
                r.end = b.vel.dot(level(m)).abs();
                r.least = r.least.min(r.end);
            }
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn floor() -> Vec<Brush> {
        vec![Brush::cuboid(vec3(-1e5, -64.0, -1e5), vec3(1e5, 0.0, 1e5))]
    }

    /// Standing on the floor, as a trace leaves a body: 1/32 u over it.
    fn standing(cv: &Convars) -> Body {
        let mut b = Body::at(vec3(0.0, DIST_EPSILON, 0.0));
        b.ground = Some(Vec3::Y);
        // One still tick to settle the ground state.
        b.step(&floor(), Intent::default(), cv);
        b
    }

    /// A wedge along z whose right face rises at `deg` from level.
    fn ramp(deg: f32) -> Vec<Brush> {
        let w = 2000.0;
        let h = w * deg.to_radians().tan();
        vec![Brush::prism(
            vec![Vec2::new(-w, 0.0), Vec2::new(0.0, 0.0), Vec2::new(-w, h)],
            -1e5,
            1e5,
        )]
    }

    fn apex(cv: &Convars, first: Intent, then: Intent) -> f32 {
        let w = floor();
        let mut b = standing(cv);
        let y0 = b.pos.y;
        let mut top = y0;
        b.step(&w, first, cv);
        for _ in 0..200 {
            top = top.max(b.pos.y);
            b.step(&w, then, cv);
        }
        top - y0
    }

    /// The standing jump: half a tick of gravity before the impulse and
    /// two halves after it on the jump tick, so at 66.67 tick the first
    /// air tick moves at 290 u/s and each later one 12 less:
    /// 0.015 · (290 + 278 + ... + 2) = 54.75 u.
    #[test]
    fn a_standing_jump_peaks_at_54_75_units_at_66_tick() {
        let cv = Convars::stock();
        let jump = Intent {
            jump: true,
            ..Intent::default()
        };
        let h = apex(&cv, jump, Intent::default());
        assert!((h - 54.75).abs() < 0.05, "{h}");
        // 100 tick: 0.01 · (293.99 + 285.99 + ... ) = 55.5 u (the more
        // ticks, the nearer the formula's 57).
        let h = apex(&Convars::surf(), jump, Intent::default());
        let want: f32 = (0..40)
            .map(|k| 301.993_38 - 8.0 - 8.0 * k as f32)
            .filter(|v| *v > 0.0)
            .sum::<f32>()
            * 0.01;
        assert!(
            (h - want).abs() < 0.05 && (h - 55.5).abs() < 0.05,
            "{h} vs {want}"
        );
    }

    /// Ducking in the air lifts the feet by half the hulls' difference
    /// (8.5 u): a jump then a duck clears 63 u; a duck then a jump (the
    /// impulse replaces the vertical speed while ducking) clears 65.
    #[test]
    fn a_crouch_jump_clears_63_and_a_duck_first_jump_65() {
        let cv = Convars::stock();
        let h = apex(
            &cv,
            Intent {
                jump: true,
                ..Intent::default()
            },
            Intent {
                duck: true,
                ..Intent::default()
            },
        );
        assert!((h - (54.75 + 8.5)).abs() < 0.1, "{h}");
        let w = floor();
        let mut b = standing(&cv);
        let y0 = b.pos.y;
        b.step(
            &w,
            Intent {
                duck: true,
                ..Intent::default()
            },
            &cv,
        );
        let mut top = y0;
        for _ in 0..200 {
            b.step(
                &w,
                Intent {
                    duck: true,
                    jump: true,
                    ..Intent::default()
                },
                &cv,
            );
            top = top.max(b.pos.y);
        }
        let h = top - y0;
        assert!((65.0..66.5).contains(&h), "{h}");
    }

    /// Held forward on flat ground: the run speed, 250, exactly; ducked,
    /// 0.34 of it.
    #[test]
    fn the_ground_speed_is_the_run_speed_and_ducked_a_third() {
        for cv in [Convars::stock(), Convars::surf()] {
            let w = floor();
            let mut b = standing(&cv);
            let fwd = Intent {
                fwd: 1.0,
                side: 1.0,
                ..Intent::default()
            };
            for _ in 0..400 {
                b.step(&w, fwd, &cv);
            }
            assert!((b.hspeed() - 250.0).abs() < 0.01, "{}", b.hspeed());
            for _ in 0..400 {
                b.step(&w, Intent { duck: true, ..fwd }, &cv);
            }
            assert!(b.ducked);
            assert!((b.hspeed() - 250.0 * 0.34).abs() < 0.01, "{}", b.hspeed());
        }
    }

    /// Let go at 250: friction 4 bleeds the speed exponentially down to
    /// `sv_stopspeed` and then linearly at stopspeed · 4 u/s². Surf's 75:
    /// ln(250/75)/4 + 75/300 = 0.55 s, 43.75 + 9.4 = 53 u. Stock's 100:
    /// ln(2.5)/4 + 0.25 = 0.48 s, 37.5 + 12.5 = 50 u.
    #[test]
    fn let_go_at_250_stops_in_about_half_a_second() {
        for (cv, want_secs, want_dist) in [
            (Convars::surf(), 0.55, 53.1),
            (Convars::stock(), 0.48, 50.0),
        ] {
            let w = floor();
            let mut b = standing(&cv);
            b.vel = vec3(0.0, 0.0, 250.0);
            let z0 = b.pos.z;
            let mut ticks = 0;
            while b.hspeed() > 0.0 && ticks < 1000 {
                b.step(&w, Intent::default(), &cv);
                ticks += 1;
            }
            let secs = ticks as f32 * cv.interval();
            let dist = b.pos.z - z0;
            assert!((secs - want_secs).abs() < 0.03, "{secs}");
            // A tick's move is at its end speed, so a hair under.
            assert!((dist - want_dist).abs() < 3.0 && dist < want_dist, "{dist}");
        }
    }

    #[test]
    fn an_18_unit_step_is_walked_and_a_19_is_not() {
        let cv = Convars::stock();
        for (h, walked) in [(18.0, true), (19.0, false)] {
            let mut w = floor();
            w.push(Brush::cuboid(
                vec3(-100.0, 0.0, 100.0),
                vec3(100.0, h, 400.0),
            ));
            let mut b = standing(&cv);
            for _ in 0..100 {
                b.step(
                    &w,
                    Intent {
                        // Looking along +z, at the step.
                        yaw: std::f32::consts::PI,
                        fwd: 1.0,
                        ..Intent::default()
                    },
                    &cv,
                );
            }
            if walked {
                assert!((b.pos.y - h).abs() < 0.1 && b.pos.z > 120.0, "{:?}", b.pos);
            } else {
                assert!(b.pos.y < 0.1 && b.pos.z < 100.0 - 15.0, "{:?}", b.pos);
            }
        }
    }

    fn stands_on(deg: f32) -> bool {
        let cv = Convars::surf();
        let w = ramp(deg);
        let h = 2000.0 * deg.to_radians().tan();
        let x = -1000.0;
        let face_y = h * (-x) / 2000.0;
        let mut b = Body::at(vec3(x, face_y + 40.0, 0.0));
        let mut ground = 0;
        for _ in 0..200 {
            b.step(&w, Intent::default(), &cv);
            ground += usize::from(b.ground.is_some());
        }
        ground > 150
    }

    /// The standable limit is a normal with 0.7 up: 45.573° from level.
    #[test]
    fn a_face_at_45_5_degrees_is_ground_and_at_45_6_a_surf() {
        assert!(stands_on(45.0));
        assert!(stands_on(45.5));
        assert!(!stands_on(45.65));
        assert!(!stands_on(55.0));
    }

    /// The strafe key held into a surf face holds you on it, and a level
    /// line along it keeps its speed exactly.
    #[test]
    fn a_surf_holds_you_and_a_level_line_keeps_its_speed() {
        let cv = Convars::surf();
        let deg = 55.0f32;
        let w = ramp(deg);
        let h = 2000.0 * deg.to_radians().tan();
        let mut b = Body::at(vec3(-1000.0, h * (1000.0 + 16.0) / 2000.0 + 2.0, 0.0));
        b.vel = vec3(0.0, 0.0, 1500.0);
        let into = Intent {
            side: -1.0,
            ..Intent::default()
        };
        for _ in 0..3 {
            b.step(&w, into, &cv);
        }
        let s0 = b.vel.z;
        for _ in 0..300 {
            b.step(&w, into, &cv);
            assert!(b.ground.is_none() && b.surf.is_some(), "{b:?}");
        }
        assert!((b.vel.z - s0).abs() / s0 < 0.001, "{} vs {s0}", b.vel.z);
    }

    /// No keys on a 55° face: you slide down it at g · sin α.
    #[test]
    fn a_surf_face_speeds_you_down_it_at_g_sin_alpha() {
        let cv = Convars::surf();
        let deg = 55.0f32;
        let w = ramp(deg);
        let h = 2000.0 * deg.to_radians().tan();
        let mut b = Body::at(vec3(-1600.0, h * (1600.0 + 16.0) / 2000.0 + 4.0, 0.0));
        for _ in 0..20 {
            b.step(&w, Intent::default(), &cv);
        }
        assert!(b.surf.is_some());
        let v0 = b.vel.length();
        for _ in 0..100 {
            let at = b.pos;
            b.step(&w, Intent::default(), &cv);
            assert!(b.ground.is_none());
            // Every tick moves: no tick is lost to the face.
            assert!((b.pos - at).length() > 0.5 * b.vel.length() * cv.interval());
        }
        let gain = b.vel.length() - v0;
        let want = 800.0 * deg.to_radians().sin();
        assert!((gain - want).abs() / want < 0.03, "{gain} vs {want}");
    }

    /// One air tick of the best strafe: the wish direction turned so that
    /// what is missing along it is the whole increment `a`
    /// (= min(airaccelerate · 250 · dt · surfaceFriction, 30)). Speed²
    /// grows by 60a − a²: 900 when a reaches the 30 u/s cap. At 66.67 tick
    /// and `sv_airaccelerate` 10, a = 37.5 → 30, except rising under
    /// 140 u/s, where surfaceFriction 0.25 makes a = 9.375: 474.6.
    fn best_strafe_gain(cv: &Convars, rising: f32) -> f32 {
        let w = floor();
        let mut b = Body::at(vec3(0.0, 3000.0, 0.0));
        b.vel = vec3(0.0, rising, 600.0);
        // The previous tick's categorise sets surfaceFriction.
        b.surface_friction = if rising > 0.0 && rising <= 140.0 {
            0.25
        } else {
            1.0
        };
        let a = (cv.airaccelerate * 250.0 * cv.interval() * b.surface_friction).min(30.0);
        // The right key's direction r = (cos ψ, 0, sin ψ) with v · r = 30 − a.
        let yaw = ((30.0 - a) / b.hspeed()).asin();
        let before = b.hspeed().powi(2);
        b.step(
            &w,
            Intent {
                yaw,
                side: 1.0,
                ..Intent::default()
            },
            cv,
        );
        b.hspeed().powi(2) - before
    }

    #[test]
    fn the_best_air_strafe_tick_adds_the_cap_squared() {
        let gain = best_strafe_gain(&Convars::surf(), -50.0);
        assert!((gain - 900.0).abs() < 1.0, "{gain}");
        let gain = best_strafe_gain(&Convars::bhop(), -50.0);
        assert!((gain - 900.0).abs() < 1.0, "{gain}");
        let gain = best_strafe_gain(&Convars::stock(), -50.0);
        assert!((gain - 900.0).abs() < 1.0, "{gain}");
        let gain = best_strafe_gain(&Convars::stock(), 100.0);
        assert!((gain - 474.6).abs() < 1.0, "{gain}");
    }

    /// A whole hop strafed as well as can be (the wish direction square to
    /// the velocity every air tick) from 300 u/s: speed² grows by 900 a
    /// tick, so about +96 u/s over a 100-tick hop's 74 air ticks and +67
    /// over a 66.67-tick hop's 49. More ticks, more gain.
    #[test]
    fn a_perfect_hop_from_300_gains_96_at_100_tick_and_67_at_66() {
        for (cv, want) in [
            (Convars::surf(), 96.0),
            (
                Convars {
                    tickrate: Tickrate::Stock,
                    ..Convars::surf()
                },
                67.0,
            ),
        ] {
            let w = floor();
            let mut b = standing(&cv);
            b.vel = vec3(0.0, 0.0, 300.0);
            let mut takeoffs = Vec::new();
            let mut air = 0u32;
            for _ in 0..400 {
                let i = Intent {
                    yaw: view::Eye::looking(Vec3::ZERO, b.vel.with_y(0.0)).yaw,
                    side: 1.0,
                    jump: true,
                    ..Intent::default()
                };
                let before = b.hspeed();
                if b.step(&w, i, &cv) == Some(Event::Jump) {
                    takeoffs.push(before);
                    if takeoffs.len() == 2 {
                        break;
                    }
                } else if takeoffs.len() == 1 && b.ground.is_none() {
                    air += 1;
                }
            }
            let gain = takeoffs.get(1).copied().unwrap_or(0.0) - 300.0;
            let theory = (300.0f32 * 300.0 + 900.0 * (air + 1) as f32).sqrt() - 300.0;
            assert!(
                (gain - theory).abs() < 1.5,
                "{gain} vs {theory} ({air} air ticks)"
            );
            assert!((gain - want).abs() < 4.0, "{gain} vs {want}");
        }
    }

    /// A held jump on the surf preset never touches the friction: each
    /// landing jumps again on the same tick and keeps every unit of speed.
    #[test]
    fn a_held_jump_keeps_every_unit_of_speed() {
        let cv = Convars::surf();
        let w = floor();
        let mut b = Body::at(vec3(0.0, 1.0, 0.0));
        b.vel = vec3(0.0, 0.0, 600.0);
        let mut jumps = 0;
        for _ in 0..400 {
            let before = b.hspeed();
            let e = b.step(
                &w,
                Intent {
                    jump: true,
                    ..Intent::default()
                },
                &cv,
            );
            if e == Some(Event::Jump) {
                jumps += 1;
                assert!(
                    (before - b.hspeed()).abs() < 1e-3,
                    "{before} {}",
                    b.hspeed()
                );
            }
        }
        assert!(jumps > 4);
    }

    /// The ticks a held jump took off on over `hops` hops of a run across
    /// the flat floor, and how high over the floor each take-off was.
    fn takeoffs(cv: &Convars, hops: usize) -> Vec<(u32, f32)> {
        let w = floor();
        let mut b = standing(cv);
        let i = Intent {
            jump: true,
            yaw: 0.3,
            fwd: 1.0,
            ..Intent::default()
        };
        let mut out = Vec::new();
        for t in 0..20_000u32 {
            let y = b.pos.y;
            if b.step(&w, i, cv) == Some(Event::Jump) {
                out.push((t, y));
                if out.len() > hops {
                    break;
                }
            }
        }
        out
    }

    /// The music's tempo is `flat_hop_ticks`, the first hop of a held jump
    /// on flat ground. The hops after it are not all that long, and that
    /// is CS:S: `CategorizePosition` calls anything within 2 u of the floor
    /// ground and leaves the feet where they are, and a held jump takes off
    /// again before `WalkMove` (whose `StayOnGround` would set them down)
    /// ever runs. So a hop that ends up to 2 u over the floor starts the
    /// next one from there, which then takes a tick longer to come down.
    /// Measured over 40 hops (the same in both surf modes):
    ///
    /// - gravity 800 at 66.67 tick: 49, 50, 49, 50, ... (49.5 a hop)
    /// - gravity 800 at 100 tick: 74, 75, 74, 75, ... (74.5)
    /// - gravity 600 (beginner) at 66.67 tick: 66, 66, 66, 66, 67, ... (66.2)
    /// - gravity 600 at 100 tick: 99, 100, 100, ... (99.67)
    ///
    /// What does hold, and is held here: every hop is `flat_hop_ticks` or
    /// one tick more, each takes off from within the probe of the floor,
    /// the pattern repeats within five hops, and the hop is the jump's:
    /// 2 J / g in the air, to within a tick and the time the probe saves.
    #[test]
    fn a_held_jump_hop_on_flat_ground_is_one_period_or_a_tick_more() {
        for (name, preset) in [("surf", Convars::surf()), ("beginner", Convars::beginner())] {
            for tickrate in [Tickrate::Stock, Tickrate::Hundred] {
                for surf_everything in [false, true] {
                    let cv = Convars {
                        tickrate,
                        surf_everything,
                        ..preset
                    };
                    let case = format!("{name} {tickrate:?} surf everything {surf_everything}");
                    let want = flat_hop_ticks(&cv);
                    let t = takeoffs(&cv, 40);
                    let gaps: Vec<u32> = t
                        .iter()
                        .zip(t.iter().skip(1))
                        .map(|(a, b)| b.0 - a.0)
                        .collect();
                    assert_eq!(gaps.len(), 40, "{case}: {t:?}");
                    assert_eq!(gaps.first(), Some(&want), "{case}");
                    assert!(
                        gaps.iter().all(|g| *g == want || *g == want + 1),
                        "{case}: flat_hop_ticks is {want}, the hops took {gaps:?}"
                    );
                    assert!(
                        t.iter()
                            .all(|(_, y)| (0.0..=GROUND_PROBE + DIST_EPSILON).contains(y)),
                        "{case}: took off from {t:?}"
                    );
                    let cycle = (1..=5)
                        .find(|c| gaps.iter().zip(gaps.iter().skip(*c)).all(|(a, b)| a == b));
                    assert!(cycle.is_some(), "{case}: no cycle in {gaps:?}");
                    let mean = gaps.iter().sum::<u32>() as f32 / gaps.len() as f32;
                    let ideal = 2.0 * cv.jump_impulse / cv.gravity * tickrate.per_second();
                    let probe = GROUND_PROBE / cv.jump_impulse * tickrate.per_second();
                    assert!(
                        (mean - ideal).abs() <= 1.0 + probe,
                        "{case}: {mean} ticks a hop vs {ideal} (probe {probe})"
                    );
                }
            }
        }
    }

    /// Stock CS:S: a held jump does not re-fire, a jump over 1.1 × 260 is
    /// cut to 286 u/s, and stamina makes the second of two quick hops lower.
    #[test]
    fn stock_caps_the_hop_and_tires_the_second_jump() {
        let cv = Convars::stock();
        let w = floor();
        let mut b = standing(&cv);
        b.vel = vec3(0.0, 0.0, 600.0);
        let jump = Intent {
            jump: true,
            ..Intent::default()
        };
        assert_eq!(b.step(&w, jump, &cv), Some(Event::Jump));
        assert!((b.hspeed() - 286.0).abs() < 0.1, "{:?}", b.vel);
        let mut again = 0;
        for _ in 0..300 {
            again += usize::from(b.step(&w, jump, &cv) == Some(Event::Jump));
        }
        assert_eq!(again, 0);
        // Two presses, the second as soon as it lands.
        let mut b = standing(&cv);
        let mut tops = Vec::new();
        let mut top = 0.0f32;
        let mut held = false;
        for _ in 0..400 {
            held = !held && b.ground.is_some();
            if b.step(
                &w,
                Intent {
                    jump: held,
                    ..Intent::default()
                },
                &cv,
            ) == Some(Event::Jump)
            {
                if top > 0.0 {
                    tops.push(top);
                }
                top = 0.0;
            }
            top = top.max(b.pos.y);
            if tops.len() == 2 {
                break;
            }
        }
        let (a, c) = (
            tops.first().copied().unwrap_or(0.0),
            tops.get(1).copied().unwrap_or(f32::MAX),
        );
        assert!((a - 54.75).abs() < 0.1 && c < a - 5.0, "{tops:?}");
    }

    #[test]
    fn one_input_script_ends_on_the_same_bits() {
        let run = || {
            let cv = Convars::surf();
            let w = floor();
            let mut b = Body::at(Vec3::ZERO);
            for t in 0..3000u32 {
                let i = Intent {
                    yaw: (t as f32 * 0.037).sin() * 2.0,
                    side: if (t / 37) % 2 == 0 { 1.0 } else { -1.0 },
                    fwd: if t < 50 { 1.0 } else { 0.0 },
                    jump: true,
                    duck: (t / 300) % 2 == 1,
                    ..Intent::default()
                };
                b.step(&w, i, &cv);
            }
            (b.pos.to_array(), b.vel.to_array())
        };
        let (a, b) = (run(), run());
        assert_eq!(a.0.map(f32::to_bits), b.0.map(f32::to_bits));
        assert_eq!(a.1.map(f32::to_bits), b.1.map(f32::to_bits));
    }

    /// Surf everything's step in the air (not CS:S): a toe that meets a
    /// ledge's side 10 u under its top is lifted onto it and keeps its
    /// speed; CS:S alone stops against the side.
    #[test]
    fn surf_everything_steps_a_toe_onto_a_ledge_css_alone_stops() {
        let mut w = floor();
        w.push(Brush::cuboid(
            vec3(-200.0, 0.0, 100.0),
            vec3(200.0, 40.0, 900.0),
        ));
        for (surf_everything, on_top) in [(false, false), (true, true)] {
            let cv = Convars {
                surf_everything,
                ..Convars::surf()
            };
            let mut b = Body::at(vec3(0.0, 31.0, 40.0));
            b.vel = vec3(0.0, -20.0, 400.0);
            for _ in 0..40 {
                b.step(&w, Intent::default(), &cv);
            }
            if on_top {
                assert!(b.pos.z > 150.0 && b.pos.y > 39.9, "{b:?}");
            } else {
                assert!(b.pos.z < 100.0 && b.hspeed() < 1.0, "{b:?}");
            }
        }
    }

    /// Surf everything's slope fix (not CS:S): landing on a slope while
    /// heading down it, the fall's speed is turned along the slope and
    /// kept; CS:S alone drops the fall and lands at the speed it had
    /// across.
    #[test]
    fn surf_everything_keeps_a_downhill_landings_speed() {
        // A 30 degree slope falling toward +x (a wedge rising toward -x).
        let w = ramp(30.0);
        let h = 2000.0 * 30f32.to_radians().tan();
        let mut landed = Vec::new();
        for surf_everything in [false, true] {
            let cv = Convars {
                surf_everything,
                ..Convars::surf()
            };
            let x = -1200.0;
            let mut b = Body::at(vec3(x, h * (-x) / 2000.0 + 60.0, 0.0));
            b.vel = vec3(300.0, -400.0, 0.0);
            let mut speed = 0.0;
            for _ in 0..60 {
                if let Some(Event::Land { speed: s, .. }) = b.step(
                    &w,
                    Intent {
                        yaw: std::f32::consts::FRAC_PI_2,
                        ..Intent::default()
                    },
                    &cv,
                ) {
                    speed = s;
                    break;
                }
            }
            landed.push(speed);
        }
        let (css, all) = (
            landed.first().copied().unwrap_or(0.0),
            landed.get(1).copied().unwrap_or(0.0),
        );
        assert!((css - 300.0).abs() < 15.0, "css landed at {css}");
        assert!(
            all > css + 100.0,
            "surf everything landed at {all}, css at {css}"
        );
    }

    /// A box swept onto a triangle stops 1/32 u short of it, edge on or
    /// face on, the same as onto a brush.
    #[test]
    fn a_triangle_stops_the_hull_one_32nd_short() {
        let tri: Vec<Brush> = Brush::triangle(
            vec3(-500.0, 0.0, -500.0),
            vec3(500.0, 0.0, -500.0),
            vec3(0.0, 0.0, 800.0),
        )
        .into_iter()
        .collect();
        assert_eq!(tri.len(), 1);
        let t = tri.trace(
            vec3(0.0, 50.0, 0.0),
            vec3(0.0, -100.0, 0.0),
            HULL_MIN,
            HULL_MAX,
        );
        assert!((t.end.y - DIST_EPSILON).abs() < 1e-4, "{t:?}");
        assert_eq!(t.normal, Vec3::Y);
        // Below it, the box's top meets its underside.
        let t = tri.trace(
            vec3(0.0, -100.0, 0.0),
            vec3(0.0, 100.0, 0.0),
            HULL_MIN,
            HULL_MAX,
        );
        assert!((t.end.y + 62.0 + DIST_EPSILON).abs() < 1e-3, "{t:?}");
        // Across its far corner (z = 800) the hull passes beyond 816.
        let t = tri.trace(
            vec3(0.0, -10.0, 900.0),
            vec3(0.0, 0.0, -200.0),
            HULL_MIN,
            HULL_MAX,
        );
        assert!((t.end.z - (816.0 + DIST_EPSILON)).abs() < 1e-3, "{t:?}");
    }
}
