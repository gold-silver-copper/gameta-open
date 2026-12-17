//! What a fortified place is built of, for every kind that is one (a keep,
//! a castle): battlements, a hollow tower climbed by a winding stair inside its wall, a
//! rib vault over a bay, and a dungeon dug under a floor.
//!
//! Every stair here is one a person walks without a jump: no step taller
//! than [`RISE`], no tread shorter than [`TREAD`] (a winding stair's at its
//! narrow inner end), [`HEADROOM`] clear over every tread and [`STAIR`]
//! clear between its sides.

use super::{Door, Room, RoomKind};
use glam::{Vec2, Vec3};
use gothic::stone::{Builder, Frame, mat};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

/// A step's height, at most.
pub const RISE: f32 = 0.21;
/// A step's tread, at least.
pub const TREAD: f32 = 0.27;
/// A winding stair's clear width.
pub const STAIR: f32 = 1.05;
/// The clear height over every tread.
pub const HEADROOM: f32 = 2.15;
/// A stone floor's thickness.
const SLAB: f32 = 0.3;
/// How far a wall's foot goes into the ground.
const FOOT: f32 = 0.3;
/// A tower's ground floor over the ground round it.
const SILL: f32 = 0.12;
/// A doorway's height.
const DOORWAY: f32 = 2.25;
/// The shortest line that has a merlon.
const MERLON: f32 = 1.2;
/// The least a hollow tower is across inside its stair: its upper floor's
/// whole middle, which the stair winds round.
const CORE: f32 = 0.35;
/// A hollow tower's walk over the ground, at least: its ground door and
/// the stair's first turn are under its upper floor.
const WALK: f32 = 4.5;
/// A hollow tower's upper chamber's height, at least: its doors and slits
/// are under its eaves.
const UPPER: f32 = 2.5;
/// The colour of a paved floor.
const PAVED: [u8; 3] = [150, 140, 128];

/// Merlons along the line from `a` to `e` (level, at the wall's top `y`),
/// `thick` deep, on the side the frame's z looks to from the line.
pub fn merlons(b: &mut Builder, a: Vec3, e: Vec3, y: f32, thick: f32) {
    let len = (e - a).with_y(0.0).length();
    if len < MERLON {
        return;
    }
    let f = Frame::wall(a.with_y(0.0), e.with_y(0.0));
    let n = ((len + 0.8) / 1.8).floor().max(1.0) as usize;
    let gap = (len - n as f32 * 1.0) / (n as f32 - 1.0).max(1.0);
    for k in 0..n {
        let x = if n == 1 {
            (len - 1.0) * 0.5
        } else {
            k as f32 * (1.0 + gap)
        };
        b.block_in(&f, Vec3::new(x, y, 0.0), Vec3::new(x + 1.0, y + 1.2, thick));
    }
}

/// A wall with battlements: `thick` deep from its outer line `a` to `e`
/// (walked with the inside on the right hand: its frame's z looks in),
/// from the height `foot` to its walk at `top`, merlons along its outer
/// edge but for `bare.0` at its start and `bare.1` at its end (where a
/// tower or a gatehouse stands on it): none where those leave no room for
/// one.
pub fn crenellated_wall(
    b: &mut Builder,
    a: Vec3,
    e: Vec3,
    (foot, top): (f32, f32),
    thick: f32,
    bare: (f32, f32),
) {
    let (a, e) = (a.with_y(0.0), e.with_y(0.0));
    let f = Frame::wall(a, e);
    let len = (e - a).length();
    b.block_in(&f, Vec3::new(0.0, foot, 0.0), Vec3::new(len, top, thick));
    // (Bare ends that meet or cross would turn the line round, and stand
    // its merlons off the wall.)
    if bare.0 + bare.1 + MERLON <= len {
        merlons(b, a + f.x * bare.0, e - f.x * bare.1, top, 0.5);
    }
}

/// A tower's plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    /// A drum: `r` is its radius.
    Round,
    /// A square: `r` is half its side.
    Square,
}

/// What ends a tower.
#[derive(Clone, Copy, Debug)]
pub enum Top {
    /// A cone (a pyramid on a square tower) as wide as the tower, `rise`
    /// tall, of slate tinted `tint`.
    Cone { rise: f32, tint: [u8; 3] },
    /// A flat roof behind merlons.
    Battlements,
    /// A flat roof behind merlons that is walked: a second flight winds on
    /// up the wall of the upper chamber, from its floor a little past the
    /// first stair's head, and out through a hatch in the roof.
    Platform,
}

/// A hollow tower to build ([`hollow_tower`]). Angles are counted round
/// its middle from +x towards +z.
#[derive(Clone, Copy, Debug)]
pub struct Tower<'a> {
    /// Its middle, on the ground.
    pub at: Vec3,
    pub plan: Plan,
    /// A square tower's turn (0: its sides along the axes).
    pub turn: f32,
    /// See [`Plan`]. `thick + STAIR + 0.35` at least (the wall, the stair
    /// and the floor's middle it winds round); and wide enough that a turn
    /// of the stair is [`HEADROOM`] under the next (about
    /// `thick + STAIR + 0.6`, with treads of [`TREAD`] at their narrow end).
    pub r: f32,
    /// Its wall's thickness.
    pub thick: f32,
    /// The wall walk's height over the ground: the floor of its upper
    /// chamber, where its stair ends. 4.5 m at least.
    pub h: f32,
    /// The upper chamber's height, to the eaves. 2.5 m at least.
    pub upper: f32,
    /// Which way its ground door looks (out to the bailey). The stair's
    /// well in the upper floor is over this door: the walk's doors and the
    /// slits stand a quarter turn from it or more.
    pub entry: f32,
    /// Whether its stair climbs clockwise seen from above (a tower's
    /// mirror image climbs the other way).
    pub clockwise: bool,
    /// Which way each door at the walk's level looks (to a wall's walk).
    pub doors: &'a [f32],
    /// Half the width of those doors.
    pub door_half: f32,
    /// Which way each arrow slit looks (one in each chamber).
    pub slits: &'a [f32],
    pub top: Top,
    pub tint: [u8; 3],
    /// What its ground chamber and its upper chamber are called.
    pub names: (&'static str, &'static str),
}

/// What [`hollow_tower`] built: its ground door, and its two chambers,
/// each with the way to it from outside that door (the upper one up the
/// stair); and after them the roof of a tower that ends in a
/// [`Top::Platform`], with the way up to it.
pub struct Raised {
    pub door: Door,
    pub rooms: Vec<Room>,
}

/// An angle as near 0 as it can be said.
fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// A tower's outline: a point of it a given way from its middle.
#[derive(Clone, Copy)]
struct Outline {
    at: Vec3,
    plan: Plan,
    turn: f32,
}

/// How many sides a drum has.
const SIDES: usize = 24;

impl Outline {
    /// How much further than its `r` the outline is, toward `a`.
    fn stretch(&self, a: f32) -> f32 {
        match self.plan {
            Plan::Round => 1.0,
            Plan::Square => {
                let (s, c) = (a - self.turn).sin_cos();
                1.0 / s.abs().max(c.abs())
            }
        }
    }

    /// The point of the outline of size `r` toward `a`, at the height `y`.
    fn point(&self, a: f32, r: f32, y: f32) -> Vec3 {
        let k = r * self.stretch(a);
        Vec3::new(self.at.x + a.cos() * k, y, self.at.z + a.sin() * k)
    }

    /// A square's corner.
    fn corner(&self, k: usize) -> f32 {
        self.turn + FRAC_PI_4 + k as f32 * FRAC_PI_2
    }

    /// The outline from `a0` round to `a1`: its two ends, and a square's
    /// corners between them.
    fn arc(&self, a0: f32, a1: f32, r: f32, y: f32) -> Vec<Vec3> {
        let mut at = vec![a0];
        if self.plan == Plan::Square {
            let mut corners: Vec<f32> = (0..4)
                .map(|k| a0 + (self.corner(k) - a0).rem_euclid(TAU))
                .filter(|c| *c > a0 + 1e-3 && *c < a1 - 1e-3)
                .collect();
            corners.sort_by(f32::total_cmp);
            at.extend(corners);
        }
        at.push(a1);
        at.into_iter().map(|a| self.point(a, r, y)).collect()
    }

    /// The whole outline of size `r`: a drum's at `cuts`, a square's corners.
    fn polygon(&self, cuts: &[f32], r: f32, y: f32) -> Vec<Vec3> {
        match self.plan {
            Plan::Round => cuts.iter().map(|&a| self.point(a, r, y)).collect(),
            Plan::Square => (0..4).map(|k| self.point(self.corner(k), r, y)).collect(),
        }
    }

    /// Which way the wall toward `a` faces, into the tower.
    fn inward(&self, a: f32) -> Vec3 {
        let a = match self.plan {
            Plan::Round => a,
            Plan::Square => ((a - self.turn) / FRAC_PI_2).round() * FRAC_PI_2 + self.turn,
        };
        -Vec3::new(a.cos(), 0.0, a.sin())
    }

    /// Where the tower's wall is cut into pieces round it: at every side
    /// of a drum (and a square's corners), and at each of `special` (an
    /// opening's sides), a side nearer one of those than a sliver's width
    /// left out. Rising, in one turn.
    fn cuts(&self, special: &[f32]) -> Vec<f32> {
        const SLIVER: f32 = 0.035;
        let mut cuts: Vec<f32> = special.iter().map(|a| a.rem_euclid(TAU)).collect();
        for k in 0..SIDES {
            let corner = self.plan == Plan::Square && k % 6 == 3;
            let a = if corner {
                self.corner(k / 6)
            } else {
                self.turn + k as f32 * TAU / SIDES as f32
            };
            if corner || special.iter().all(|s| wrap(a - s).abs() > SLIVER) {
                cuts.push(a.rem_euclid(TAU));
            }
        }
        cuts.sort_by(f32::total_cmp);
        cuts.dedup_by(|a, c| (*a - *c).abs() < 1e-4);
        cuts
    }
}

/// Each cut with the next, the last with the first a turn on.
fn between(cuts: &[f32]) -> impl Iterator<Item = (f32, f32)> + '_ {
    cuts.iter()
        .zip(cuts.iter().skip(1).chain(cuts.first()))
        .map(|(&a, &c)| (a, if c > a { c } else { c + TAU }))
}

/// An opening in a tower's wall: toward `at`, `half` either side of it,
/// between the heights `y`.
#[derive(Clone, Copy)]
struct Gap {
    at: f32,
    half: f32,
    y: (f32, f32),
}

/// The heights `y` without `gaps`: what is left of a wall beside, under
/// and over its openings.
fn standing(y: (f32, f32), gaps: impl Iterator<Item = (f32, f32)>) -> Vec<(f32, f32)> {
    let mut left = vec![y];
    for (g0, g1) in gaps {
        left = left
            .into_iter()
            .flat_map(|(a, c)| [(a, c.min(g0)), (a.max(g1), c)])
            .filter(|(a, c)| c - a > 1e-3)
            .collect();
    }
    left
}

/// A genuinely hollow tower, round or square, climbed inside: a ground
/// chamber with a door to the bailey and arrow slits, a stair winding up
/// the inside of its wall (solid under its first steps, then a flight of
/// slabs one walks under) to an upper chamber level with the wall walk,
/// its floor open over the stair's last steps, with a door to each wall's
/// walk, under a cone or battlements. Its wall, floors, roof and its
/// door's leaf (which stands open outside) are the shell; its stair and
/// its sconces the inside.
///
/// None, and nothing built, of a tower no stair can be walked in: one
/// narrower, lower or with a lower upper chamber than [`Tower`] says; one
/// whose stair cannot be turned clear of its ground door, or passes under
/// its own next turn with less than [`HEADROOM`]; one whose well leaves no
/// floor to step off onto, or reaches a door of the walk; one whose
/// flight to a walked roof ([`Top::Platform`]) has no room between the
/// stair's head and its well, or stands before a door of the walk.
pub fn hollow_tower(b: &mut Builder, t: &Tower) -> Option<Raised> {
    /// A step's thickness where one walks under the stair.
    const STEP: f32 = 0.28;
    let o = Outline {
        at: t.at,
        plan: t.plan,
        turn: t.turn,
    };
    let d = if t.clockwise { -1.0 } else { 1.0 };
    let (ri, rs) = (t.r - t.thick, t.r - t.thick - STAIR);
    let finite = t.r.is_finite()
        && t.thick.is_finite()
        && t.h.is_finite()
        && t.upper.is_finite()
        && t.door_half.is_finite();
    if !finite
        || t.thick <= 0.0
        || rs < CORE
        || t.h < WALK
        || t.upper < UPPER
        || (!t.doors.is_empty() && t.door_half < 0.45)
    {
        return None;
    }
    let rc = rs + STAIR * 0.5;
    let (ground, floor) = (t.at.y, t.at.y + SILL);
    let walk = ground + t.h;
    let eaves = walk + t.upper;
    // --- The stair: how many steps, and how much of the turn each takes.
    let n = ((walk - floor) / RISE).ceil().max(1.0) as usize;
    let rise = (walk - floor) / n as f32;
    let tread = |k: usize| floor + (k + 1) as f32 * rise;
    // (The last tread is the upper floor itself, which is open over every
    // step it would hang too low over.)
    let open = (0..n - 1)
        .filter(|&k| tread(k) + HEADROOM > walk - SLAB)
        .count()
        + 1;
    let half_of = |at: f32, half: f32| (half / (ri * o.stretch(at))).min(1.0).asin();
    let entry_half = half_of(t.entry, 0.62);
    // (A step one cannot walk under is not over the ground door: the
    // stair is stretched until its foot is clear of it.)
    let low = |k: usize| tread(k) - STEP < floor + DOORWAY + 0.1;
    let top_of = |step: f32| t.entry + d * open as f32 * step * 0.5;
    let clear = |step: f32| {
        let top = top_of(step);
        (0..n - 1).filter(|&k| low(k)).all(|k| {
            let mid = top - d * (n as f32 - k as f32 - 1.5) * step;
            wrap(mid - t.entry).abs() >= entry_half + 0.15 + step * 0.5
        })
    };
    // (The least turn a step takes: a tread's least, straight across its
    // narrow end.)
    let least = 2.0 * (TREAD / (2.0 * rs)).asin();
    let step = (0..=40)
        .map(|i| least * 1.02_f32.powi(i))
        .find(|&step| clear(step))?;
    // Where the stair is after `s` steps (after all but one, at the
    // well's end: the upper floor).
    let top = top_of(step);
    let turn_at = |s: f32| top - d * (n as f32 - 1.0 - s) * step;
    let well_half = open as f32 * step * 0.5;
    let in_well = |a: f32| wrap(a - t.entry).abs() < well_half;
    // (A stair of more than a turn goes under itself: under the step
    // `over` steps on.)
    let over = (TAU / step).floor();
    let headroom = n as f32 - 1.0 <= over || over * rise - STEP >= HEADROOM;
    // (Past the well there is floor to step off onto, and no door of the
    // walk opens over the well.)
    let landing = well_half + 2.0 * step < PI;
    let doors_clear = t
        .doors
        .iter()
        .all(|&at| wrap(at - t.entry).abs() >= well_half + half_of(at, t.door_half));
    // --- A walked roof's flight: `LAND` steps on from the stair's head,
    // on round the wall, to the roof's top; the roof is open over every
    // step it would hang too low over (and one more).
    const LAND: f32 = 3.0;
    let platform = matches!(t.top, Top::Platform);
    let deck = eaves + SLAB;
    let m = ((deck - walk) / RISE).ceil().max(1.0) as usize;
    let rise_up = (deck - walk) / m as f32;
    let tread_up = |j: usize| walk + (j + 1) as f32 * rise_up;
    let up_at = |s: f32| top + d * (LAND + s) * step;
    // (How far round from the stair's head, the way the stairs climb.)
    let along = |a: f32| (d * (a - top)).rem_euclid(TAU);
    let flight = (LAND * step, (LAND + m as f32 - 1.0) * step);
    let open_up = (0..m - 1)
        .filter(|&j| tread_up(j) + HEADROOM > eaves)
        .count()
        + 1;
    let hatch = ((flight.1 - open_up as f32 * step).max(0.0), flight.1);
    let in_flight = |a: f32, by: f32| (flight.0 - by..flight.1 + by).contains(&along(a));
    let in_hatch = |a: f32| platform && (hatch.0..hatch.1).contains(&along(a));
    let flight_fits = !platform
        || (flight.1 + 2.0 * step + 2.0 * well_half <= TAU
            && t.doors
                .iter()
                .all(|&at| !in_flight(at, half_of(at, t.door_half) + 0.1)));
    if !(headroom && landing && doors_clear && flight_fits) {
        return None;
    }
    // --- The openings, and where the wall is cut.
    let door_top = walk + (t.upper - 0.4).min(2.4);
    let mut gaps = vec![Gap {
        at: t.entry,
        half: entry_half,
        y: (floor, floor + DOORWAY),
    }];
    gaps.extend(t.doors.iter().map(|&at| Gap {
        at,
        half: half_of(at, t.door_half),
        y: (walk, door_top),
    }));
    for &at in t.slits {
        let half = 0.08 / (t.r * o.stretch(at));
        for y in [
            (floor + 1.0, floor + 2.2),
            (walk + 1.0, walk + (t.upper - 0.5).min(2.0)),
        ] {
            gaps.push(Gap { at, half, y });
        }
    }
    let special: Vec<f32> = gaps
        .iter()
        .flat_map(|g| [g.at - g.half, g.at + g.half])
        .chain([t.entry - well_half, t.entry + well_half])
        .chain(
            platform
                .then_some([top + d * hatch.0, top + d * hatch.1])
                .into_iter()
                .flatten(),
        )
        .collect();
    let cuts = o.cuts(&special);

    // --- The shell: the wall, the two floors, the roof.
    let was = b.inner_now();
    b.inner(false);
    b.of(mat::STONE).tinted(t.tint);
    for (a0, a1) in between(&cuts) {
        let mid = (a0 + a1) * 0.5;
        let holes = gaps
            .iter()
            .filter(|g| wrap(mid - g.at).abs() < g.half)
            .map(|g| g.y);
        for (y0, y1) in standing((ground - FOOT, eaves), holes) {
            b.prism(
                &[
                    o.point(a0, ri, y0),
                    o.point(a1, ri, y0),
                    o.point(a1, t.r, y0),
                    o.point(a0, t.r, y0),
                ],
                Vec3::Y * (y1 - y0),
            );
        }
    }
    b.of(mat::FLOOR).tinted(PAVED);
    b.prism(
        &o.polygon(&cuts, ri, ground - FOOT),
        Vec3::Y * (FOOT + SILL),
    );
    // (The upper floor: its middle whole, and round it all but the well.)
    b.prism(&o.polygon(&cuts, rs, walk - SLAB), Vec3::Y * SLAB);
    for (a0, a1) in between(&cuts) {
        if in_well((a0 + a1) * 0.5) {
            continue;
        }
        b.prism(
            &[
                o.point(a0, rs, walk - SLAB),
                o.point(a1, rs, walk - SLAB),
                o.point(a1, ri, walk - SLAB),
                o.point(a0, ri, walk - SLAB),
            ],
            Vec3::Y * SLAB,
        );
    }
    match t.top {
        Top::Cone { rise, tint } => {
            b.of(mat::SLATE).tinted(tint);
            b.cone(&o.polygon(&cuts, t.r, eaves), t.at.with_y(eaves + rise));
        }
        Top::Battlements | Top::Platform => {
            b.of(mat::STONE).tinted(t.tint);
            if platform {
                // (Its middle whole, and round it all but the hatch.)
                b.prism(&o.polygon(&cuts, rs, eaves), Vec3::Y * SLAB);
                for (a0, a1) in between(&cuts) {
                    let from = if in_hatch((a0 + a1) * 0.5) { ri } else { rs };
                    b.prism(
                        &[
                            o.point(a0, from, eaves),
                            o.point(a1, from, eaves),
                            o.point(a1, t.r, eaves),
                            o.point(a0, t.r, eaves),
                        ],
                        Vec3::Y * SLAB,
                    );
                }
            } else {
                b.prism(&o.polygon(&cuts, t.r, eaves), Vec3::Y * SLAB);
            }
            for (k, (a0, a1)) in between(&cuts).enumerate() {
                if k % 2 == 0 && a1 - a0 > 0.1 {
                    b.prism(
                        &[
                            o.point(a0, t.r - 0.5, eaves + SLAB),
                            o.point(a1, t.r - 0.5, eaves + SLAB),
                            o.point(a1, t.r, eaves + SLAB),
                            o.point(a0, t.r, eaves + SLAB),
                        ],
                        Vec3::Y * 1.2,
                    );
                }
            }
        }
    }
    // The ground door's leaf, of studded planks, stood open beside it.
    let out = -o.inward(t.entry);
    let hinge = t.entry - d * (entry_half + 0.04);
    b.of(mat::DOOR).tinted([255; 3]);
    b.block_in(
        &Frame {
            o: o.point(hinge, t.r - 0.05, ground - 0.1),
            x: out,
            y: Vec3::Y,
            z: out.cross(Vec3::Y) * -d,
        },
        Vec3::ZERO,
        Vec3::new(1.1, DOORWAY + 0.1, 0.07),
    );

    // --- The inside: the stair, a sconce in each chamber.
    b.inner(true);
    b.of(mat::STONE).tinted(t.tint);
    for k in 0..n - 1 {
        let (a, c) = (turn_at(k as f32), turn_at(k as f32 + 1.0));
        let (a0, a1) = (a.min(c), a.max(c));
        // (Solid under the first steps; after them a slab, its outer end
        // let into the wall.)
        let under = if tread(k) - floor <= 1.2 {
            floor - 0.02
        } else {
            tread(k) - STEP
        };
        let mut plan = vec![o.point(a0, rs, under), o.point(a1, rs, under)];
        plan.extend(o.arc(a0, a1, ri + 0.06, under).into_iter().rev());
        b.prism(&plan, Vec3::Y * (tread(k) - under));
    }
    // (A walked roof's flight: solid under every step, on the upper floor.)
    for j in 0..if platform { m - 1 } else { 0 } {
        let (a, c) = (up_at(j as f32), up_at(j as f32 + 1.0));
        let (a0, a1) = (a.min(c), a.max(c));
        let under = walk - 0.02;
        let mut plan = vec![o.point(a0, rs, under), o.point(a1, rs, under)];
        plan.extend(o.arc(a0, a1, ri + 0.06, under).into_iter().rev());
        b.prism(&plan, Vec3::Y * (tread_up(j) - under));
    }
    let beside = t.entry + d * (entry_half + 0.25);
    gothic::church::sconce(
        b,
        o.point(beside, ri - 0.03, floor),
        o.inward(beside),
        floor,
        9.0,
    );
    // (The upper one across from the well, clear of the doors and slits.)
    let clear = |a: f32| {
        t.doors
            .iter()
            .all(|&at| wrap(a - at).abs() > half_of(at, t.door_half) + 0.2)
            && t.slits.iter().all(|&at| wrap(a - at).abs() > 0.15)
            && wrap(a - t.entry).abs() > well_half + 0.25
            && !(platform && in_flight(a, 0.25))
    };
    if let Some(a) = (0..9)
        .map(|k| t.entry + PI + ((k + 1) / 2) as f32 * 0.3 * if k % 2 == 0 { 1.0 } else { -1.0 })
        .find(|&a| clear(a))
    {
        gothic::church::sconce(b, o.point(a, ri - 0.03, walk), o.inward(a), walk, 9.0);
    }
    b.inner(was);
    b.of(mat::STONE).tinted(t.tint);

    // --- Its door, its chambers, and the way to each.
    let door = Door {
        outside: o.point(t.entry, t.r, ground) + out,
        inside: o.point(t.entry, (rs - 0.8).max(0.2), floor),
    };
    let before = turn_at(-1.4);
    let mut up = vec![
        door.outside,
        door.inside,
        o.point(before, (rs - 0.5).max(0.2), floor),
        o.point(before, rc, floor),
    ];
    up.extend((0..n - 1).map(|k| o.point(turn_at(k as f32 + 0.5), rc, tread(k))));
    up.extend([
        o.point(turn_at(n as f32 - 0.4), rc, walk),
        o.point(turn_at(n as f32 + 0.9), rc, walk),
        t.at.with_y(walk) - out * 0.5,
    ]);
    let reach = Vec3::new(ri, 0.0, ri);
    // (A chamber's box lies wholly inside the wall even after world-aligned
    // re-boxing at 45 degrees: a square of half-side ri/2 re-boxed at any
    // turn has corners at most ri from the middle, strictly inside the drum.)
    let within = match t.plan {
        Plan::Round => reach * 0.5,
        Plan::Square => reach,
    };
    // (To the roof: as to the upper chamber, then up its own flight.)
    let mut onto: Vec<Vec3> = up
        .iter()
        .take(up.len().saturating_sub(1))
        .copied()
        .collect();
    onto.extend((0..m - 1).map(|j| o.point(up_at(j as f32 + 0.5), rc, tread_up(j))));
    onto.extend([
        o.point(up_at(m as f32 - 0.4), rc, deck),
        o.point(up_at(m as f32 + 0.9), rc, deck),
    ]);
    let mut rooms = vec![
        Room {
            kind: RoomKind::Chamber,
            name: t.names.0,
            lo: t.at.with_y(floor) - within,
            hi: t.at.with_y(walk - SLAB) + within,
            way: vec![door.outside, door.inside, t.at.with_y(floor)],
        },
        Room {
            kind: RoomKind::Chamber,
            name: t.names.1,
            lo: t.at.with_y(walk) - within,
            hi: t.at.with_y(eaves) + within,
            way: up,
        },
    ];
    if platform {
        rooms.push(Room {
            kind: RoomKind::Roof,
            name: "a tower's roof",
            lo: t.at.with_y(deck) - reach,
            hi: t.at.with_y(deck + 2.4) + reach,
            way: onto,
        });
    }
    Some(Raised { door, rooms })
}

/// A rib vault over the bay `lo..hi` (x and z): four webs of stone that
/// spring from its corners at the height `spring` and climb `rise` to its
/// keystone, a rib under each diagonal and a boss where they meet. The
/// webs are seen from below only: a floor, a roof or the ground is over them.
pub fn ribbed_bay(b: &mut Builder, lo: Vec2, hi: Vec2, spring: f32, rise: f32, tint: [u8; 3]) {
    let key = (lo + hi) * 0.5;
    let corners = [lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)];
    b.of(mat::STONE).tinted(tint);
    for (&a, &c) in corners.iter().zip(corners.iter().cycle().skip(1)) {
        b.web(key, a, c, spring, rise, 6);
    }
    b.of(mat::RIB).tinted(tint);
    for corner in corners {
        b.rib(corner, key, spring, rise, 0.24, 0.26);
    }
    b.column(
        Vec3::new(key.x, spring + rise - 0.42, key.y),
        0.26,
        0.36,
        8,
        0.0,
    );
}

/// A vaulted ceiling over `lo..hi`: `bays.0` by `bays.1` rib vaults
/// ([`ribbed_bay`]) side by side, an arch of two ribs across between each
/// two of them.
pub fn vaulted_ceiling(
    b: &mut Builder,
    lo: Vec2,
    hi: Vec2,
    bays: (usize, usize),
    spring: f32,
    rise: f32,
    tint: [u8; 3],
) {
    let (nx, nz) = (bays.0.max(1), bays.1.max(1));
    let size = (hi - lo) / Vec2::new(nx as f32, nz as f32);
    let at = |i: usize, j: usize| lo + size * Vec2::new(i as f32, j as f32);
    for i in 0..nx {
        for j in 0..nz {
            ribbed_bay(b, at(i, j), at(i + 1, j + 1), spring, rise, tint);
            // The arches to the bays before this one, across x and across z.
            b.of(mat::RIB).tinted(tint);
            let mut arch = |from: Vec2, to: Vec2| {
                let mid = (from + to) * 0.5;
                b.rib(from, mid, spring, rise, 0.3, 0.3);
                b.rib(to, mid, spring, rise, 0.3, 0.3);
            };
            if i > 0 {
                arch(at(i, j), at(i, j + 1));
            }
            if j > 0 {
                arch(at(i, j), at(i + 1, j));
            }
        }
    }
}

/// What [`dungeon_pit`] dug.
pub struct Pit {
    /// The stair's well in the floor above (x and z, low and high
    /// corners): that floor is left open here, and the ground with it
    /// ([`super::Built::pits`]).
    pub hole: (Vec2, Vec2),
    /// The dungeon's floor.
    pub floor: f32,
    /// The vaulted chamber behind the door of the lobby at the stair's
    /// foot: its open floor.
    pub chamber: (Vec2, Vec2),
    /// The dungeon (no way to it is given: it is under the floor the
    /// stair's head is in, wherever that is).
    pub room: Room,
}

/// A dungeon dug under the footprint `inner` (the inner faces of the
/// walls over it, `wall` thick; 7 m deep and 5 m wide at least): walls and
/// a floor of stone 3.3 m under `top`, the level of the floor above,
/// whose underside is at `under`. A straight stair goes down along the low
/// x wall from that floor, its foot toward low z, in a well of its own
/// (open to the storey above, so every tread has its headroom); at its
/// foot a lobby with a sconce, and through a door a chamber under a rib
/// vault. The walls and the floor are the shell (they keep the ground
/// out); the stair, the partitions and the vault the inside.
pub fn dungeon_pit(
    b: &mut Builder,
    inner: (Vec2, Vec2),
    wall: f32,
    (top, under): (f32, f32),
    tint: [u8; 3],
) -> Pit {
    const DEPTH: f32 = 3.3;
    /// The stair's width, its treads, the floor behind its head, the lobby
    /// before its foot, a partition's thickness.
    const WIDE: f32 = 1.2;
    const RUN: f32 = 0.26;
    const LANDING: f32 = 1.4;
    const LOBBY: f32 = 1.8;
    const PART: f32 = 0.35;
    let (lo, hi) = inner;
    let floor = top - DEPTH;
    let steps = (DEPTH / RISE).ceil().max(1.0) as usize;
    let rise = DEPTH / steps as f32;
    let run = steps as f32 * RUN;
    let head = (hi.y - LANDING).min(lo.y + LOBBY + run);
    let foot = head - run;
    let hole = (Vec2::new(lo.x, foot), Vec2::new(lo.x + WIDE, head));
    let chamber = (Vec2::new(lo.x + WIDE + PART, foot + PART), hi);

    // --- The shell: the walls under the walls above, and the floor.
    let was = b.inner_now();
    b.inner(false);
    b.of(mat::STONE).tinted(tint);
    for (a, c) in [
        (
            Vec2::new(lo.x - wall, lo.y - wall),
            Vec2::new(lo.x, hi.y + wall),
        ),
        (
            Vec2::new(hi.x, lo.y - wall),
            Vec2::new(hi.x + wall, hi.y + wall),
        ),
        (Vec2::new(lo.x, lo.y - wall), Vec2::new(hi.x, lo.y)),
        (Vec2::new(lo.x, hi.y), Vec2::new(hi.x, hi.y + wall)),
    ] {
        b.block(
            Vec3::new(a.x, floor - FOOT, a.y),
            Vec3::new(c.x, under, c.y),
        );
    }
    b.of(mat::FLOOR).tinted(PAVED);
    b.block(
        Vec3::new(lo.x, floor - FOOT, lo.y),
        Vec3::new(hi.x, floor, hi.y),
    );

    // --- The inside.
    b.inner(true);
    b.of(mat::STONE).tinted(tint);
    // The stair, solid under every step.
    for i in 0..steps {
        let z = foot + i as f32 * RUN;
        b.block(
            Vec3::new(lo.x, floor - 0.02, z),
            Vec3::new(lo.x + WIDE, floor + (i + 1) as f32 * rise, z + RUN),
        );
    }
    // What is behind its head, under the landing; the wall between its
    // well and the chamber.
    b.block(
        Vec3::new(lo.x, floor, head),
        Vec3::new(lo.x + WIDE, under, hi.y),
    );
    b.block(
        Vec3::new(lo.x + WIDE, floor, foot + PART),
        Vec3::new(lo.x + WIDE + PART, under, hi.y),
    );
    // The chamber's front wall, its door in the middle (under the vault's
    // arch at its highest).
    let f = Frame::wall(
        Vec3::new(lo.x + WIDE, 0.0, foot),
        Vec3::new(hi.x, 0.0, foot),
    );
    let len = hi.x - lo.x - WIDE;
    let mid = PART + (len - PART) * 0.5;
    let door = [
        Vec2::new(mid + 0.6, floor + 0.02),
        Vec2::new(mid + 0.6, floor + DOORWAY - 0.1),
        Vec2::new(mid - 0.6, floor + DOORWAY - 0.1),
        Vec2::new(mid - 0.6, floor + 0.02),
    ];
    b.panel(
        &f,
        Vec2::new(0.0, floor),
        Vec2::new(len, under),
        &door,
        0.0,
        PART,
    );
    let spring = floor + 1.0;
    vaulted_ceiling(
        b,
        chamber.0,
        chamber.1,
        (1, 1),
        spring,
        under - 0.08 - spring,
        tint,
    );
    // A sconce in the lobby, on the wall the stair comes down toward.
    gothic::church::sconce(
        b,
        Vec3::new(lo.x + WIDE + 1.0, floor, lo.y),
        Vec3::Z,
        floor,
        8.0,
    );
    b.inner(was);
    b.of(mat::STONE).tinted(tint);
    Pit {
        hole,
        floor,
        chamber,
        room: Room {
            kind: RoomKind::Cellar,
            name: "the dungeon",
            lo: Vec3::new(lo.x, floor, lo.y),
            hi: Vec3::new(hi.x, under, hi.y),
            way: Vec::new(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::walk::{Walker, tests::follow};

    /// A tower of every plan and height is built of closed pieces, right
    /// side out, and a walker climbs it: in at its ground door, up the
    /// stair to its upper chamber, out at each of the walk's doors.
    #[test]
    fn a_hollow_tower_is_closed_and_climbed() -> Result<(), String> {
        for (plan, r, h, clockwise) in [
            (Plan::Round, 3.7, 6.0, false),
            (Plan::Round, 4.1, 9.0, true),
            (Plan::Round, 3.4, 12.5, false),
            (Plan::Square, 3.6, 7.4, true),
            (Plan::Square, 4.0, 5.0, false),
        ] {
            let name = format!("a {plan:?} tower of {r} m, {h} m to its walk");
            let doors = [1.9, -1.8];
            let mut b = Builder::default();
            let raised = hollow_tower(
                &mut b,
                &Tower {
                    at: Vec3::new(10.0, 0.0, 10.0),
                    plan,
                    turn: 0.0,
                    r,
                    thick: 0.7,
                    h,
                    upper: 3.6,
                    entry: 0.3,
                    clockwise,
                    doors: &doors,
                    door_half: 1.0,
                    slits: &[PI, 2.7],
                    top: if clockwise {
                        Top::Battlements
                    } else {
                        Top::Cone {
                            rise: 6.0,
                            tint: [96, 104, 120],
                        }
                    },
                    tint: [176, 170, 156],
                    names: ("the guardroom", "the upper chamber"),
                },
            )
            .ok_or(format!("{name}: no tower"))?;
            let built = super::super::Built::from(b).whole();
            let tris: Vec<[Vec3; 3]> = built.stone.triangles().collect();
            let ends = built
                .pieces
                .iter()
                .skip(1)
                .copied()
                .chain([built.stone.indices.len() as u32]);
            for (&from, to) in built.pieces.iter().zip(ends) {
                let piece: Vec<mesh::Tri> = tris
                    .iter()
                    .take(to as usize / 3)
                    .skip(from as usize / 3)
                    .map(|t| mesh::flat(*t))
                    .collect();
                if let Some(f) = mesh::check::closed(&piece).first() {
                    return Err(format!("{name}: the piece at {from}: {f}"));
                }
            }
            let at = |x: f32, z: f32| Vec3::new(x, 0.0, z);
            let ground = [
                [at(0.0, 0.0), at(0.0, 20.0), at(20.0, 20.0)],
                [at(0.0, 0.0), at(20.0, 20.0), at(20.0, 0.0)],
            ];
            let solid = crate::solid::of(built.stone.triangles().chain(ground));
            for room in &raised.rooms {
                let start = room.way.first().copied().unwrap_or_default();
                let mut walker = Walker::new(start, 0.0);
                follow(&mut walker, &solid, &room.way, false)
                    .map_err(|e| format!("{name}, to {}: {e}", room.name))?;
                let p = walker.pos();
                if !(walker.grounded() && (p.y - room.lo.y).abs() < 0.3) {
                    return Err(format!("{name}: the way to {} ends at {p}", room.name));
                }
                if room.lo.y < 1.0 {
                    continue;
                }
                // The stair's law, of every step as it was built (the way
                // has a point on each tread's middle): it rises a step's
                // most at most, from the one before, from the floor and
                // to the walk; its tread is whole from its narrow end to
                // its wide one and from near one edge to near the other,
                // and a tread's least from the next at the narrow end; a
                // head is clear over all of it; and a body as wide as the
                // least clear width passes.
                let stair: Vec<Vec3> = room
                    .way
                    .iter()
                    .copied()
                    .filter(|w| w.y > 0.2 && w.y < h - 0.01)
                    .collect();
                assert!(stair.len() as f32 > h * 4.0, "{name}: its stair's way");
                let o = Outline {
                    at: Vec3::new(10.0, 0.0, 10.0),
                    plan,
                    turn: 0.0,
                };
                let (ri, rs) = (r - 0.7, r - 0.7 - STAIR);
                let toward = |w: Vec3| (w.z - o.at.z).atan2(w.x - o.at.x);
                let top_of = |p: Vec3| {
                    crate::solid::ground(&solid, p.x, p.z, p.y + 0.1, p.y - 0.3)
                        .ok_or(format!("{name}: no tread under {p}"))
                };
                let mut under = SILL;
                for (k, w) in stair.iter().enumerate() {
                    let y = top_of(*w)?;
                    if !(y - under > 0.01 && y - under <= RISE + 1e-3) {
                        return Err(format!("{name}: step {k} rises {:.3} m", y - under));
                    }
                    under = y;
                    let a = toward(*w);
                    let turn = match (stair.get(k + 1), k.checked_sub(1)) {
                        (Some(next), _) => wrap(toward(*next) - a),
                        (None, Some(j)) => stair.get(j).map_or(0.0, |b| wrap(a - toward(*b))),
                        (None, None) => 0.0,
                    };
                    if let Some(next) = stair.get(k + 1) {
                        let narrow = o.point(toward(*next), rs, 0.0) - o.point(a, rs, 0.0);
                        if narrow.length() < TREAD - 1e-3 {
                            return Err(format!(
                                "{name}: step {k}'s tread is {:.3} m at its narrow end",
                                narrow.length()
                            ));
                        }
                    }
                    for across in [-0.42, 0.0, 0.42] {
                        let at = a + turn * across;
                        let reach = o.stretch(at);
                        for out in [rs + 0.05 / reach, (rs + ri) * 0.5, ri - 0.12 / reach] {
                            let p = o.point(at, out, y);
                            if (top_of(p)? - y).abs() > 1e-3 {
                                return Err(format!("{name}: step {k} is not whole at {p}"));
                            }
                            let head = solid
                                .headroom(p + Vec3::Y * 0.05)
                                .map_or(f32::MAX, |r| r + 0.05);
                            if head < HEADROOM - 1e-3 {
                                return Err(format!(
                                    "{name}: {head:.3} m of headroom over step {k} at {p}"
                                ));
                            }
                        }
                    }
                    if solid.push(*w + Vec3::Y * 1.0, 0.475).is_some() {
                        return Err(format!("{name}: less than 0.95 m clear at {w}"));
                    }
                }
                if h - under > RISE + 1e-3 {
                    return Err(format!("{name}: {:.3} m up to its walk", h - under));
                }
                for &a in &doors {
                    let mut walker = Walker::new(p, 0.0);
                    let out = Vec3::new(a.cos(), 0.0, a.sin()) * (r + 0.6);
                    let to = Vec3::new(10.0, p.y, 10.0) + out;
                    // (Onto the door's sill: beyond it is the wall's walk,
                    // which stands only where a castle builds it.)
                    follow(&mut walker, &solid, &[to - out.normalize() * 1.0], false)
                        .map_err(|e| format!("{name}, out at the door toward {a}: {e}"))?;
                }
            }
        }
        Ok(())
    }

    /// A tower too narrow, too low or with a door of its walk over its
    /// stair's well is refused, and nothing of it is built.
    #[test]
    fn a_tower_no_stair_fits_in_is_not_built() {
        let good = Tower {
            at: Vec3::ZERO,
            plan: Plan::Round,
            turn: 0.0,
            r: 3.7,
            thick: 0.7,
            h: 6.0,
            upper: 3.6,
            entry: 0.3,
            clockwise: false,
            doors: &[1.9, -1.8],
            door_half: 1.0,
            slits: &[PI],
            top: Top::Battlements,
            tint: [176; 3],
            names: ("below", "above"),
        };
        assert!(hollow_tower(&mut Builder::default(), &good).is_some());
        for (why, bad) in [
            ("no middle", Tower { r: 2.0, ..good }),
            (
                "a turn under the next",
                Tower {
                    r: 0.7 + STAIR + CORE,
                    ..good
                },
            ),
            ("too low", Tower { h: 3.0, ..good }),
            ("a low upper chamber", Tower { upper: 1.2, ..good }),
            (
                "a door over the well",
                Tower {
                    doors: &[0.5],
                    ..good
                },
            ),
            (
                "zero walk door width",
                Tower {
                    door_half: 0.0,
                    ..good
                },
            ),
            (
                "infinite height",
                Tower {
                    h: f32::INFINITY,
                    ..good
                },
            ),
        ] {
            let mut b = Builder::default();
            assert!(hollow_tower(&mut b, &bad).is_none(), "{why}: built");
            assert!(b.stone.vertices.is_empty(), "{why}: stone was laid");
        }
    }

    /// A wall's merlons stand on it between its bare ends, and a wall
    /// whose bare ends meet or cross has none.
    #[test]
    fn a_wall_bare_from_end_to_end_has_no_merlons() {
        let (len, top, thick) = (6.0, 5.0, 1.5);
        let over = |bare: (f32, f32)| {
            let mut b = Builder::default();
            let (a, e) = (Vec3::ZERO, Vec3::X * len);
            crenellated_wall(&mut b, a, e, (0.0, top), thick, bare);
            let all: Vec<Vec3> = b.stone.vertices.iter().map(|v| Vec3::from(v.pos)).collect();
            let f = Frame::wall(a, e);
            for p in &all {
                let (x, z) = ((*p - a).dot(f.x), (*p - a).dot(f.z));
                assert!(
                    (-1e-3..=len + 1e-3).contains(&x) && (-1e-3..=thick + 1e-3).contains(&z),
                    "bare {bare:?}: stone off the wall at {p}"
                );
            }
            all.iter().filter(|p| p.y > top + 0.01).count()
        };
        assert!(over((1.0, 1.0)) > 0, "a wall with room has merlons");
        for bare in [(3.0, 3.0), (4.0, 3.5), (2.5, 2.5), (7.0, 0.0)] {
            assert_eq!(over(bare), 0, "bare {bare:?}: merlons");
        }
    }

    /// A vault stays between its springing and its crown, and its ribs
    /// and boss are closed pieces under its webs.
    #[test]
    fn a_vault_stands_between_its_springing_and_its_crown() {
        let mut b = Builder::default();
        let (spring, rise) = (1.0, 1.7);
        vaulted_ceiling(
            &mut b,
            Vec2::new(0.0, 0.0),
            Vec2::new(9.0, 6.0),
            (2, 1),
            spring,
            rise,
            [170; 3],
        );
        assert_eq!(b.sheets.len(), 8, "four webs a bay");
        for v in &b.stone.vertices {
            let y = v.pos[1];
            assert!(
                y > spring - 0.4 && y < spring + rise + 0.05,
                "a vault's stone at {y}"
            );
            assert!(v.pos.iter().all(|c| c.is_finite()));
        }
    }
}
