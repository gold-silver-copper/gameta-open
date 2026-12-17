//! A mountain tile's pass (`map.rs`): a mountainside, and one road up it.
//!
//! The street out of the city the tile is entered from runs to their
//! shared edge; from there the road runs on level with it for a few
//! metres, goes through the ridge along the edge in a tunnel, and climbs
//! the mountainside in hairpins and S-bends to a car park at the top that
//! looks back over the city. It is
//! narrow tarmac, one lane each way, with a gutter each side, guard rails
//! wherever the land falls away from it, cat's-eyes and chevron boards on
//! its bends, lay-bys, forest, and rock faces where it is cut into the hill.
//! Driven up it is an uphill run; driven back down, a downhill one.
//!
//! The road is laid first, as tangents between circles (each bend is part
//! of a circle the road goes round, a hairpin a tight one), sampled every
//! [`STEP`] metres into stations, each with its height: the grade is held
//! under [`GRADE`], gentler round a hairpin, and eased from one to the next.
//! The land is made round the road: a mountainside that rises with the
//! distance from the city as the road does, with long swells on it, easing
//! into the range's own heights (`city::Wild`) towards the tile's other
//! edges, so it meets the land of the tiles round it; near
//! the road, the road's own height, falling or rising to that over a bank:
//! a rock face where the hill stands above the road (a cutting), a slope
//! down where the road stands above the hill (with a rail along it).
//! Through the ridge the road does not shape the land: the hill stands over
//! it and the road is a surface under it, as a street is under a deck.
//!
//! Whatever asks the mountain tile's `City` for the ground or the road is
//! answered from here (`City::height`, `City::surface`, `City::kerb_at`,
//! `City::near`), so the wheels, the solver and the drawn meshes ask the
//! same functions as they do in a city.

pub mod mesh;

use crate::sets::nightline::city::{
    Between, City, EXTENT, FACE, KERB, LAMP_HEIGHT, LAMP_IN, LANE, Lamp, RAIL, Rail,
    SODIUM,
};
use glam::{DVec2, Vec3};
use seed::Rng;
use seed::num::smoothstep;
use std::f64::consts::{PI, TAU};
use xpbd::DVec3;

/// From the centre line to the carriageway's edge: one lane each way.
pub const HALF: f64 = LANE + 0.4;
/// The gutter past each edge, covered with concrete flush with the road: how wide.
pub const GUTTER: f64 = 0.7;
/// From the carriageway's edge to where the land's bank begins.
pub const SHOULDER: f64 = GUTTER + 0.8;
/// From the carriageway's edge to a guard rail.
pub const RAIL_OUT: f64 = GUTTER + 0.4;
/// The road's stations are this many metres apart.
pub const STEP: f64 = 2.0;
/// The least radius of the road's centre line: a hairpin's.
pub const PIN: f64 = 16.0;
/// The steepest the road climbs anywhere, and round a hairpin.
pub const GRADE: f64 = 0.10;
pub const PIN_GRADE: f64 = 0.08;
/// The farthest a bank reaches past the shoulder.
const REACH: f64 = 24.0;
/// A tunnel: from its middle to its walls, and from its road to its crown.
pub const TUBE: f64 = 5.0;
pub const ROOF: f64 = 5.6;
/// The least hill over a tunnel's road.
const COVER: f64 = 8.0;
/// How far either side of a tunnel's middle its headwalls reach.
pub const HEADWALL: f64 = 16.0;
/// The road stays within this of the edge it enters by.
pub const DEPTH: f64 = 768.0;
/// The car park at the top: its half width, and how long it is.
pub const PARK: f64 = 12.0;
const PARK_LONG: f64 = 46.0;
/// Over its first metres the road is level with the city's street it runs
/// on from.
pub const BRIDGE: f64 = 6.0;
/// The road's lamps stand this far apart along it (and at its hairpins).
pub const LAMP_GAP: f64 = 40.0;
/// Over this many metres more the street's kerbs beside it ease away.
const KERBED: f64 = 8.0;
/// Towards the tile's other edges, over this many metres, the land eases
/// into the range's own heights.
const MEET: f64 = 300.0;
/// An S-bend's bends each turn at least this much (radians), the second
/// beginning within this many metres of the first's end.
pub const S_TURN: f64 = 0.35;
pub const S_GAP: f64 = 60.0;
/// A lay-by: at least this much wider than the lane, over at least this long.
pub const LAY_BY_WIDE: f64 = 2.5;
pub const LAY_BY_LONG: f64 = 30.0;
/// The land's field of heights: this many metres apart.
const FIELD: f64 = 1.0;
/// Over this many metres past the shoulder the land eases from the worked
/// out height to the field's.
const BAND: f64 = 2.0;
/// The cells the road and the rails are found by, m a side.
const CELL: f64 = 16.0;

/// The turn of `v` by a right angle (towards what the city calls its right).
pub fn perp(v: DVec2) -> DVec2 {
    DVec2::new(-v.y, v.x)
}

/// Where the land lies: `u` along the edge the tile is entered by, `w` in
/// from it.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    origin: DVec2,
    along: DVec2,
    out: DVec2,
}

impl Frame {
    pub fn world(&self, l: DVec2) -> DVec2 {
        self.origin + self.along * l.x + self.out * l.y
    }
    pub fn local(&self, p: DVec2) -> DVec2 {
        let d = p - self.origin;
        DVec2::new(d.dot(self.along), d.dot(self.out))
    }
    /// A way in the land's terms, as the world has it.
    pub fn way(&self, v: DVec2) -> DVec2 {
        self.along * v.x + self.out * v.y
    }
}

/// A place on the road's centre line, in the land's terms.
#[derive(Clone, Copy, Debug)]
pub struct Station {
    pub at: DVec2,
    pub dir: DVec2,
    /// How far along the road, and the road's height there.
    pub s: f64,
    pub y: f64,
    /// The carriageway from the centre line, to the left and to the right.
    pub half: [f64; 2],
    /// How sharply it bends (1/m; above 0 to the right).
    pub bend: f64,
    /// In the car park at the top (no paint).
    pub park: bool,
}

/// A hairpin: the circle the road goes round, and where along the road.
#[derive(Clone, Copy, Debug)]
pub struct Pin {
    pub centre: DVec2,
    pub radius: f64,
    pub s: [f64; 2],
}

/// How each rail is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// A steel guard rail on posts.
    Guard,

    /// Drawn as part of something else (a tunnel's wall, a headwall).
    Hidden,
}

/// A patch of fog lying on the hill: where its middle is, and how far it reaches.
#[derive(Clone, Copy, Debug)]
pub struct Fog {
    pub centre: DVec3,
    pub radius: f64,
}

/// Lists of what is in each cell of the land.
#[derive(Clone, Debug, Default)]
struct Grid {
    lo: DVec2,
    cell: f64,
    n: [usize; 2],
    lists: Vec<Vec<u32>>,
}

impl Grid {
    fn new(lo: DVec2, hi: DVec2) -> Grid {
        Grid::of(lo, hi, CELL)
    }
    fn of(lo: DVec2, hi: DVec2, cell: f64) -> Grid {
        let n = [
            ((hi.x - lo.x) / cell).ceil().max(1.0) as usize,
            ((hi.y - lo.y) / cell).ceil().max(1.0) as usize,
        ];
        Grid {
            lo,
            cell,
            n,
            lists: vec![Vec::new(); n[0] * n[1]],
        }
    }
    fn index(&self, l: DVec2) -> Option<usize> {
        let i = ((l.x - self.lo.x) / self.cell).floor();
        let j = ((l.y - self.lo.y) / self.cell).floor();
        (i >= 0.0 && j >= 0.0 && (i as usize) < self.n[0] && (j as usize) < self.n[1])
            .then(|| j as usize * self.n[0] + i as usize)
    }
    fn span(&self, lo: DVec2, hi: DVec2) -> impl Iterator<Item = usize> + '_ {
        let cell = self.cell;
        let c = |v: f64, o: f64, n: usize| {
            (((v - o) / cell).floor().max(0.0) as usize).min(n.saturating_sub(1))
        };
        let (i0, i1) = (c(lo.x, self.lo.x, self.n[0]), c(hi.x, self.lo.x, self.n[0]));
        let (j0, j1) = (c(lo.y, self.lo.y, self.n[1]), c(hi.y, self.lo.y, self.n[1]));
        let w = self.n[0];
        (j0..=j1).flat_map(move |j| (i0..=i1).map(move |i| j * w + i))
    }
    fn add(&mut self, lo: DVec2, hi: DVec2, id: u32) {
        let cells: Vec<usize> = self.span(lo, hi).collect();
        for c in cells {
            if let Some(list) = self.lists.get_mut(c) {
                list.push(id);
            }
        }
    }
    fn at(&self, l: DVec2) -> &[u32] {
        self.index(l)
            .and_then(|c| self.lists.get(c))
            .map_or(&[], |v| v.as_slice())
    }
    /// Everything in the cells round `l` out to `reach`, once each.
    fn round(&self, l: DVec2, reach: f64) -> Vec<u32> {
        let r = DVec2::splat(reach);
        let mut ids: Vec<u32> = self
            .span(l - r, l + r)
            .filter_map(|c| self.lists.get(c))
            .flatten()
            .copied()
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }
}

/// A circle the road goes round: centre, radius, which way (1: towards
/// the right), how steep the road is round it and on the straight after it.
#[derive(Clone, Copy, Debug)]
struct Turn {
    c: DVec2,
    r: f64,
    sense: f64,
    grade: f64,
    after: f64,
    pin: bool,
}

#[derive(Clone, Copy, Debug)]
enum Piece {
    Straight {
        a: DVec2,
        b: DVec2,
    },
    Arc {
        c: DVec2,
        r: f64,
        sense: f64,
        from: f64,
        sweep: f64,
    },
}

impl Piece {
    fn length(&self) -> f64 {
        match *self {
            Piece::Straight { a, b } => a.distance(b),
            Piece::Arc { r, sweep, .. } => r * sweep,
        }
    }
    /// The place, the way and the bend `t` along it.
    fn at(&self, t: f64) -> (DVec2, DVec2, f64) {
        match *self {
            Piece::Straight { a, b } => {
                let d = (b - a).normalize_or(DVec2::Y);
                (a + d * t, d, 0.0)
            }
            Piece::Arc {
                c, r, sense, from, ..
            } => {
                let ang = from + sense * t / r;
                let n = DVec2::new(ang.cos(), ang.sin());
                (c + n * r, perp(n) * sense, sense / r)
            }
        }
    }
}

/// The line that leaves `a` and arrives at `b`, each gone round its own
/// way: where it leaves, where it arrives.
fn tangent(a: &Turn, b: &Turn) -> Option<(DVec2, DVec2)> {
    let d = b.c - a.c;
    let k = b.r * b.sense - a.r * a.sense;
    let l2 = d.length_squared() - k * k;
    if l2 < 1.0 {
        return None;
    }
    let way = DVec2::from_angle(-k.atan2(l2.sqrt())).rotate(d.normalize_or(DVec2::Y));
    Some((
        a.c - perp(way) * (a.sense * a.r),
        b.c - perp(way) * (b.sense * b.r),
    ))
}

/// The road from `start` (heading out, +w) round each of `turns` in turn to
/// `end`: its pieces with their grades, and which of the arcs are hairpins.
fn lay(start: DVec2, first: f64, turns: &[Turn], end: DVec2) -> Option<Vec<(Piece, f64, bool)>> {
    let t0 = turns.first()?;
    let touch = t0.c - perp(DVec2::Y) * (t0.sense * t0.r);
    if (touch.x - start.x).abs() > 1e-6 || touch.y < start.y + 10.0 {
        return None;
    }
    let mut pieces = vec![(Piece::Straight { a: start, b: touch }, first, false)];
    let mut entry = touch;
    for (i, t) in turns.iter().enumerate() {
        let next = turns.get(i + 1).copied().unwrap_or(Turn {
            c: end,
            r: 0.0,
            sense: 1.0,
            grade: 0.0,
            after: 0.0,
            pin: false,
        });
        let (leave, arrive) = tangent(t, &next)?;
        let angle = |p: DVec2| {
            let d = p - t.c;
            d.y.atan2(d.x)
        };
        let from = angle(entry);
        let sweep = (t.sense * (angle(leave) - from)).rem_euclid(TAU);
        pieces.push((
            Piece::Arc {
                c: t.c,
                r: t.r,
                sense: t.sense,
                from,
                sweep,
            },
            t.grade,
            t.pin,
        ));
        pieces.push((
            Piece::Straight {
                a: leave,
                b: arrive,
            },
            t.after,
            false,
        ));
        entry = arrive;
    }
    Some(pieces)
}

/// The base of the land: how it rises with the distance from the city.
#[derive(Clone, Debug, Default)]
struct Base {
    /// The height every 16 m out, from 16 m inside the edge.
    rise: Vec<f64>,
    /// The ridge along the city's edge, the swells' height and phases,
    /// and whether the land meets the city's at its edge (`at`'s `edge`).
    ridge: f64,
    swell: f64,
    phase: [f64; 4],
    edge: bool,
}

const ROW: f64 = 16.0;

impl Base {
    fn rise_at(&self, w: f64) -> f64 {
        let k = (w + ROW) / ROW;
        let i = k.floor().max(0.0);
        let f = (k - i).clamp(0.0, 1.0);
        let at = |i: f64| {
            self.rise
                .get(i as usize)
                .or(self.rise.last())
                .copied()
                .unwrap_or(0.0)
        };
        at(i) + (at(i + 1.0) - at(i)) * f
    }

    fn ridge_at(&self, w: f64) -> f64 {
        if w < 45.0 {
            self.ridge * smoothstep(0.0, 1.0, (w - 6.0) / 39.0)
        } else {
            self.ridge * (1.0 - smoothstep(0.0, 1.0, (w - 45.0) / 60.0))
        }
    }

    /// The land at `l`, before the road; `edge` is the city's ground at
    /// the edge there.
    fn at(&self, l: DVec2, edge: f64) -> f64 {
        let (u, w) = (l.x, l.y);
        let [a, b, c, d] = self.phase;
        let swell = self.swell
            * smoothstep(0.0, 1.0, (w - 90.0) / 150.0)
            * (0.55 * (u / 97.0 + a).sin() * (w / 71.0 + b).sin()
                + 0.3 * ((u + w) / 53.0 + c).sin()
                + 0.15 * ((u - 1.7 * w) / 31.0 + d).sin());
        let mut h = self.rise_at(w) + self.ridge_at(w) + swell;
        if self.edge {
            h += (edge - self.rise_at(0.0)) * (1.0 - smoothstep(0.0, 1.0, w / 60.0));
        }
        h
    }
}

/// The road as seen from a place: how far from its centre line (and to
/// which side), how far along it, its height and its half width there.
#[derive(Clone, Copy, Debug)]
struct Seen {
    d: f64,
    s: f64,
    /// Where along the road's line `l` is (past a segment's end, past it):
    /// which side of a tunnel's mouth it is on.
    line: f64,
    y: f64,
    half: f64,
}

pub struct Mountain {
    pub frame: Frame,
    pub stations: Vec<Station>,
    /// Where along the road the tunnel runs.
    pub tunnel: Option<[f64; 2]>,
    /// Where the car park at the top begins along the road.
    pub park: f64,
    pub pins: Vec<Pin>,
    pub rails: Vec<Rail>,
    pub looks: Vec<Look>,
    /// Trees: each a trunk from its foot as solid as a lamp post.
    pub trees: Vec<Lamp>,
    pub fogs: Vec<Fog>,
    base: Base,
    /// A proving ground's: the land is its hillside alone (on a mountain
    /// tile it eases into the range's heights towards the tile's other edges).
    everywhere: bool,
    /// The land's bounds (u, w), the road's segments by cell, and the rails and trees.
    pub lo: DVec2,
    pub hi: DVec2,
    segments: Grid,
    /// The same, only those whose carriageway or banks' foot is near.
    close: Grid,
    /// The land's height every [`FIELD`] metres from `lo` (the road's
    /// carriageway and shoulders are worked out where they are asked for).
    field: Vec<f32>,
    field_n: [usize; 2],
    rail_cells: Grid,
    tree_cells: Grid,
}

impl Mountain {
    /// The pass on the mountain tile `city`, entered by its edge at `z`
    /// (its middle at 0; `z` is EXTENT or -EXTENT, towards the city it is
    /// entered from), the road beginning `x` along that edge.
    pub fn entered(city: &City, z: f64, x: f64) -> Option<Mountain> {
        let frame = if z > 0.0 {
            Frame {
                origin: DVec2::new(0.0, z),
                along: DVec2::new(-1.0, 0.0),
                out: DVec2::new(0.0, -1.0),
            }
        } else {
            Frame {
                origin: DVec2::new(0.0, z),
                along: DVec2::new(1.0, 0.0),
                out: DVec2::new(0.0, 1.0),
            }
        };
        let u = frame.local(DVec2::new(x, z)).x;
        let mut draw = Rng::stream(city.seed.into(), 0x2c1b_3a77, 0);
        let start = DVec2::new(u, 0.0);
        let y0 = city.land(frame.world(start).x, frame.world(start).y);
        for _ in 0..60 {
            if let Some(m) = Mountain::try_pass(city, frame, u, &mut draw, start, y0) {
                return Some(m);
            }
        }
        None
    }

    fn try_pass(
        city: &City,
        frame: Frame,
        u0: f64,
        draw: &mut Rng,
        start: DVec2,
        y0: f64,
    ) -> Option<Mountain> {
        let sigma = if draw.unit() < 0.5 { 1.0 } else { -1.0 };
        let slope = draw.between(0.36, 0.46);
        let grade = draw.between(0.08, 0.092).min(GRADE);
        let wv = draw.between(118.0, 146.0);
        let mid = (u0 + sigma * draw.between(40.0, 180.0)).clamp(-420.0, 420.0);
        let room = EXTENT - 150.0 - mid.abs();
        let r1 = draw.between(36.0, 60.0);
        let mut turns = vec![Turn {
            c: DVec2::new(u0 + sigma * r1, wv),
            r: r1,
            sense: -sigma,
            grade: 0.03,
            after: grade,
            pin: false,
        }];
        // The hairpins: zig-zag up the hill, a run of short legs among long ones.
        let cluster = 2 + draw.below(2);
        let mut side = sigma;
        let mut last_u = u0;
        let mut w = wv;
        let mut k = 0;
        let mut pins: Vec<(f64, f64, f64)> = Vec::new();
        loop {
            let reach = if (cluster..cluster + 3).contains(&k) {
                draw.between(75.0, 105.0)
            } else {
                draw.between(210.0, 320.0)
            }
            .min(room);
            let u = mid + side * reach;
            let rise = grade * (u - last_u).abs() / slope;
            let next = w + rise.max(if k == 0 { 30.0 } else { 40.0 });
            if next > DEPTH - 230.0 {
                break;
            }
            pins.push((u, next, side));
            last_u = u;
            w = next;
            side = -side;
            k += 1;
        }
        if pins.len() < 4 {
            return None;
        }
        for (i, &(u, w, side)) in pins.iter().enumerate() {
            // An S-bend on a long leg before this hairpin: the road swings
            // out round one circle and back round another beside it, by
            // twenty to thirty metres over eighty to a hundred and ten.
            if i > 0
                && let Some(&(pu, pw, _)) = pins.get(i - 1)
                && (u - pu).abs() > 300.0
            {
                let (a, b) = (DVec2::new(pu, pw), DVec2::new(u, w));
                let len = a.distance(b);
                let l = (b - a).normalize_or(DVec2::X);
                let mut s = if draw.unit() < 0.5 { 1.0 } else { -1.0 };
                let f = draw.between(0.3, 0.45);
                let apart = draw.between(80.0, 110.0) / len;
                for f in [f, f + apart] {
                    let r = draw.between(40.0, 60.0);
                    let swing = draw.between(20.0, 30.0);
                    turns.push(Turn {
                        c: a.lerp(b, f) + perp(l) * (s * (r - swing)),
                        r,
                        sense: s,
                        grade,
                        after: grade,
                        pin: false,
                    });
                    s = -s;
                }
            }
            turns.push(Turn {
                c: DVec2::new(u, w),
                r: PIN + draw.between(0.0, 4.0),
                sense: side,
                grade: 0.06_f64.min(PIN_GRADE),
                after: grade,
                pin: true,
            });
        }
        let &(lu, lw, lside) = pins.last()?;
        let fu = mid - lside * draw.between(150.0, 240.0);
        let end = DVec2::new(fu, lw + (grade * (fu - lu).abs() / slope).max(30.0));
        if end.y > DEPTH - 110.0 {
            return None;
        }
        let pieces = lay(start, 0.012, &turns, end)?;
        // Every bend turns as a bend of its kind does.
        for (piece, _, pin) in &pieces {
            match *piece {
                Piece::Arc { sweep, .. } => {
                    let ok = if *pin {
                        (130f64.to_radians()..235f64.to_radians()).contains(&sweep)
                    } else {
                        sweep < 150f64.to_radians()
                    };
                    if !ok {
                        return None;
                    }
                }
                Piece::Straight { .. } => {
                    if piece.length() < 6.0 {
                        return None;
                    }
                }
            }
        }
        if pieces
            .last()
            .is_none_or(|p| p.0.length() < PARK_LONG + 40.0)
        {
            return None;
        }
        let mut m = Mountain::from_pieces(&pieces, y0, frame, false)?;
        let inside = m
            .stations
            .iter()
            .all(|st| st.at.x.abs() < EXTENT - 90.0 && st.at.y < DEPTH - 80.0 && st.at.y > -1.0);
        if !inside || !m.apart() || m.s_bends().len() < 2 {
            return None;
        }
        m.lay_bys();
        if m.lay_bys_along().len() < 2 || !m.apart() {
            return None;
        }
        m.index_road();
        m.base = Base {
            ridge: draw.between(24.0, 30.0),
            swell: draw.between(9.0, 14.0),
            phase: [
                draw.between(0.0, TAU),
                draw.between(0.0, TAU),
                draw.between(0.0, TAU),
                draw.between(0.0, TAU),
            ],
            edge: true,
            ..m.base.clone()
        };
        m.bore(city);
        m.sow(city);
        m.finish(city, draw, true);
        Some(m)
    }

    /// A proving ground for the car: on a plain hillside (in the city
    /// `city`, the land everywhere), a road of five hairpins in series with
    /// short legs between them, up from a straight to a turning place at the
    /// top, rails at its drops and nothing else.
    #[cfg(test)]
    pub fn proving(city: &City) -> Option<Mountain> {
        let grade = 0.07;
        let slope = 0.3;
        let wv = 40.0;
        let mut turns = vec![Turn {
            c: DVec2::new(30.0, wv),
            r: 30.0,
            sense: -1.0,
            grade: 0.03,
            after: grade,
            pin: false,
        }];
        let (mut w, mut last, mut side) = (wv, 0.0, 1.0);
        for reach in [80.0, 90.0, 75.0, 95.0, 80.0] {
            let u = side * reach;
            w += (grade * f64::abs(u - last) / slope).max(30.0);
            turns.push(Turn {
                c: DVec2::new(u, w),
                r: PIN + 1.0,
                sense: side,
                grade: 0.06,
                after: grade,
                pin: true,
            });
            last = u;
            side = -side;
        }
        let end = DVec2::new(side * 140.0, w + 50.0);
        let pieces = lay(DVec2::new(0.0, -4.0), 0.0, &turns, end)?;
        let frame = Frame {
            origin: DVec2::ZERO,
            along: DVec2::X,
            out: DVec2::Y,
        };
        let mut m = Mountain::from_pieces(&pieces, 0.0, frame, true)?;
        m.sow(city);
        m.finish(city, &mut Rng::new(7), false);
        Some(m)
    }

    /// The road sampled from its pieces, its grade eased, its height summed
    /// from `y0`; the land's rise made from it.
    fn from_pieces(
        pieces: &[(Piece, f64, bool)],
        y0: f64,
        frame: Frame,
        everywhere: bool,
    ) -> Option<Mountain> {
        let total: f64 = pieces.iter().map(|p| p.0.length()).sum();
        let n = (total / STEP).floor() as usize;
        let mut stations = Vec::with_capacity(n + 1);
        let mut grades = Vec::with_capacity(n + 1);
        let mut pins = Vec::new();
        let (mut k, mut begun) = (0usize, 0.0);
        for (piece, _, pin) in pieces {
            if *pin && let Piece::Arc { c, r, .. } = *piece {
                pins.push(Pin {
                    centre: frame.world(c),
                    radius: r,
                    s: [begun, begun + piece.length()],
                });
            }
            begun += piece.length();
        }
        begun = 0.0;
        for i in 0..=n {
            let s = i as f64 * STEP;
            while let Some((p, _, _)) = pieces.get(k)
                && s > begun + p.length()
                && k + 1 < pieces.len()
            {
                begun += p.length();
                k += 1;
            }
            let (piece, g, _) = pieces.get(k)?;
            let (at, dir, bend) = piece.at(s - begun);
            let park = s > total - PARK_LONG;
            stations.push(Station {
                at,
                dir,
                s,
                y: 0.0,
                half: [HALF; 2],
                bend,
                park,
            });
            grades.push(if s > total - PARK_LONG - 24.0 {
                0.0
            } else {
                *g
            });
        }
        // Eased: each grade the mean of those within 30 m.
        let ease = 15usize;
        let eased: Vec<f64> = (0..grades.len())
            .map(|i| {
                let lo = i.saturating_sub(ease);
                let hi = (i + ease).min(grades.len() - 1);
                let part = grades.get(lo..=hi).unwrap_or(&[]);
                part.iter().sum::<f64>() / part.len().max(1) as f64
            })
            .collect();
        let mut y = y0;
        let mut last = eased.first().copied().unwrap_or(0.0);
        for (st, &g) in stations.iter_mut().zip(&eased) {
            y += STEP * (g + last) * 0.5;
            if st.s == 0.0 {
                y = y0;
            }
            st.y = y;
            last = g;
            if st.park {
                let k = smoothstep(0.0, 1.0, (st.s - (total - PARK_LONG)) / 14.0);
                st.half = [HALF + (PARK - HALF) * k; 2];
            }
        }
        let park = total - PARK_LONG;
        let (mut lo, mut hi) = (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN));
        for st in &stations {
            lo = lo.min(st.at);
            hi = hi.max(st.at);
        }
        let (lo, hi) = if everywhere {
            (lo - DVec2::splat(120.0), hi + DVec2::splat(120.0))
        } else {
            (DVec2::new(-EXTENT, -ROW), DVec2::new(EXTENT, DEPTH))
        };
        let mut m = Mountain {
            frame,
            stations,
            tunnel: None,
            park,
            pins,
            rails: Vec::new(),
            looks: Vec::new(),
            trees: Vec::new(),
            fogs: Vec::new(),
            base: Base::default(),
            everywhere,
            lo,
            hi,
            segments: Grid::new(lo - DVec2::splat(CELL), hi + DVec2::splat(CELL)),
            close: Grid::new(lo - DVec2::splat(CELL), hi + DVec2::splat(CELL)),
            field: Vec::new(),
            field_n: [0; 2],
            rail_cells: Grid::new(lo - DVec2::splat(CELL), hi + DVec2::splat(CELL)),
            tree_cells: Grid::new(lo - DVec2::splat(CELL), hi + DVec2::splat(CELL)),
        };
        m.base.rise = m.rise();
        m.index_road();
        Some(m)
    }

    /// The land's rise every 16 m out: the mean height of the road there,
    /// carried on past its last station a little further up, then level.
    fn rise(&self) -> Vec<f64> {
        let rows = ((self.hi.y + ROW) / ROW).ceil().max(1.0) as usize + 2;
        let mut rise: Vec<Option<f64>> = (0..rows)
            .map(|i| {
                let w = i as f64 * ROW - ROW;
                let (sum, weight) = self
                    .stations
                    .iter()
                    .filter_map(|st| {
                        let k = 1.0 - (st.at.y - w).abs() / 30.0;
                        (k > 0.0).then_some((st.y * k, k))
                    })
                    .fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
                (weight > 0.0).then(|| sum / weight)
            })
            .collect();
        let first = rise.iter().flatten().next().copied().unwrap_or(0.0);
        let mut last: Option<(f64, usize)> = None;
        for (i, r) in rise.iter_mut().enumerate() {
            match (*r, last) {
                (Some(v), _) => last = Some((v, i)),
                (None, Some((v, at))) => {
                    *r = Some(v + 0.3 * ROW * ((i - at) as f64).min(4.0));
                }
                (None, None) => *r = Some(first),
            }
        }
        rise.into_iter().map(|r| r.unwrap_or(first)).collect()
    }

    fn index_road(&mut self) {
        let grow = DVec2::splat(PARK + SHOULDER + REACH + 4.0);
        let near = |a: &Station, b: &Station| {
            DVec2::splat(
                a.half[0].max(a.half[1]).max(b.half[0]).max(b.half[1]) + SHOULDER + BAND + 1.0,
            )
        };
        let (lo, hi) = (self.lo - DVec2::splat(CELL), self.hi + DVec2::splat(CELL));
        let (mut grid, mut close) = (Grid::new(lo, hi), Grid::of(lo, hi, 4.0));
        for (i, pair) in self.stations.windows(2).enumerate() {
            if let [a, b] = pair {
                let (lo, hi) = (a.at.min(b.at), a.at.max(b.at));
                grid.add(lo - grow, hi + grow, i as u32);
                close.add(lo - near(a, b), hi + near(a, b), i as u32);
            }
        }
        self.segments = grid;
        self.close = close;
    }

    /// No two parts of the road come near each other but where one runs on
    /// into the other.
    fn apart(&self) -> bool {
        let near = 2.0 * (HALF + SHOULDER) + 8.0;
        let mut grid = Grid::new(self.lo, self.hi);
        for (i, st) in self.stations.iter().enumerate() {
            grid.add(st.at, st.at, i as u32);
        }
        self.stations.iter().all(|a| {
            grid.round(a.at, near).into_iter().all(|j| {
                self.stations.get(j as usize).is_none_or(|b| {
                    (a.s - b.s).abs() < 60.0
                        || a.at.distance(b.at) > near + a.half[0].max(b.half[0]) - HALF
                })
            })
        })
    }

    /// A lay-by on the downhill side of each long straight: three metres
    /// more of tarmac over thirty, eased in and out over twelve.
    fn lay_bys(&mut self) {
        let mut runs: Vec<(usize, usize)> = Vec::new();
        let mut from: Option<usize> = None;
        for (i, st) in self.stations.iter().enumerate() {
            let straight = st.bend.abs() < 1e-4 && !st.park && st.at.y > 160.0;
            match (straight, from) {
                (true, None) => from = Some(i),
                (false, Some(f)) => {
                    runs.push((f, i));
                    from = None;
                }
                _ => {}
            }
        }
        for (a, b) in runs {
            if (b - a) as f64 * STEP < 90.0 {
                continue;
            }
            let mid = (a + b) / 2;
            let Some(st) = self.stations.get(mid) else {
                continue;
            };
            // Downhill is towards the city (-w).
            let side = if perp(st.dir).y < 0.0 { 1 } else { 0 };
            let centre = st.s;
            for st in self.stations.get_mut(a..b).into_iter().flatten() {
                let d = (st.s - centre).abs();
                let k = 1.0 - smoothstep(0.0, 1.0, (d - 15.0) / 12.0);
                if let Some(h) = st.half.get_mut(side) {
                    *h = HALF + 3.0 * k;
                }
            }
        }
    }

    /// Where the road runs through the ridge: the first stretch of its way
    /// out with more than [`COVER`] of hill over it. Its ends fall a quarter
    /// of the way between metre lines (the ground is drawn on them; the
    /// road is measured every half metre).
    fn bore(&mut self, city: &City) {
        let covered: Vec<f64> = self
            .stations
            .iter()
            .filter(|st| st.bend == 0.0 && st.dir.y > 0.999_999 && st.at.y > 4.0 && st.at.y < 140.0)
            .filter(|st| self.base_at(city, st.at) - st.y > COVER)
            .map(|st| st.s)
            .collect();
        let Some(&first) = covered.first() else {
            return;
        };
        let mut last = first;
        for &s in &covered {
            if s - last > STEP + 0.1 {
                break;
            }
            last = s;
        }
        if last - first > 20.0 {
            self.tunnel = Some([first - 0.25, last + 0.25]);
        }
    }

    /// Rails, the land's edge, trees and fog, and the lists they are found by.
    fn finish(&mut self, city: &City, draw: &mut Rng, wild: bool) {
        self.guard(city);
        if wild {
            self.structures();
            self.plant(city);
            self.mist(draw);
        }
        let mut cells = std::mem::take(&mut self.rail_cells);
        for (i, r) in self.rails.iter().enumerate() {
            let (a, b) = (self.local(r.a), self.local(r.b));
            cells.add(a.min(b) - DVec2::ONE, a.max(b) + DVec2::ONE, i as u32);
        }
        self.rail_cells = cells;
        let mut cells = std::mem::take(&mut self.tree_cells);
        for (i, t) in self.trees.iter().enumerate() {
            let l = self.local(t.foot);
            cells.add(l, l, i as u32);
        }
        self.tree_cells = cells;
    }

    fn local(&self, p: DVec3) -> DVec2 {
        self.frame.local(DVec2::new(p.x, p.z))
    }

    fn up(&self, l: DVec2, y: f64) -> DVec3 {
        let p = self.frame.world(l);
        DVec3::new(p.x, y, p.y)
    }

    fn push(&mut self, rail: Rail, look: Look) {
        self.rails.push(rail);
        self.looks.push(look);
    }

    /// A guard rail along every edge of the road the land falls away from,
    /// and round the outside of every hairpin.
    fn guard(&mut self, city: &City) {
        let n = self.stations.len();
        for side in [-1.0, 1.0] {
            let k = usize::from(side > 0.0);
            let marked: Vec<bool> = (0..n)
                .map(|i| {
                    let Some(st) = self.stations.get(i) else {
                        return false;
                    };
                    if self.in_tunnel(st.s) || st.s < BRIDGE + 2.0 {
                        return false;
                    }
                    let half = st.half.get(k).copied().unwrap_or(HALF);
                    let outer = st.bend * side < -1.0 / 40.0;
                    // The land past the shoulder falling away: a step down
                    // near it, or a slope down steeper than one in four.
                    let below =
                        [(1.2, 0.35), (3.0, 0.75), (6.0, 1.5)]
                            .iter()
                            .any(|&(out, fall)| {
                                let beyond =
                                    st.at + perp(st.dir) * (side * (half + SHOULDER + out));
                                self.terrain(city, beyond) < st.y - fall
                            });
                    outer || below
                })
                .collect();
            let near = |i: usize| {
                (i.saturating_sub(2)..=(i + 2).min(n - 1))
                    .any(|j| marked.get(j).copied().unwrap_or(false))
            };
            for i in 0..n.saturating_sub(1) {
                let (Some(a), Some(b)) = (self.stations.get(i), self.stations.get(i + 1)) else {
                    continue;
                };
                if !(near(i) && near(i + 1)) || self.in_tunnel(a.s) || self.in_tunnel(b.s) {
                    continue;
                }
                if a.s < BRIDGE + 2.0 {
                    continue;
                }
                let at = |st: &Station| {
                    let half = st.half.get(k).copied().unwrap_or(HALF);
                    let l = st.at + perp(st.dir) * (side * (half + RAIL_OUT));
                    self.up(l, st.y)
                };
                let rail = Rail {
                    top: RAIL,
                    a: at(a),
                    b: at(b),
                    drop: 0.4,
                    glow: Vec3::ZERO,
                    open: false,
                };
                self.push(rail, Look::Guard);
            }
        }
        // Round the turning place at the top.
        if let Some(end) = self.stations.last().copied() {
            let r = end.half[0] + RAIL_OUT;
            let ring = |k: usize| {
                let a = -PI * 0.5 + PI * k as f64 / 8.0;
                end.at + DVec2::from_angle(a).rotate(end.dir) * r
            };
            for k in 0..8 {
                let (a, b) = (ring(k), ring(k + 1));
                self.push(
                    Rail {
                        top: RAIL,
                        a: self.up(a, end.y),
                        b: self.up(b, end.y),
                        drop: 0.4,
                        glow: Vec3::ZERO,
                        open: false,
                    },
                    Look::Guard,
                );
            }
        }
    }

    /// The tunnel's walls and headwalls.
    fn structures(&mut self) {
        let made = self.structure_rails();
        for (r, look) in made {
            self.push(r, look);
        }
    }

    fn structure_rails(&self) -> Vec<(Rail, Look)> {
        let mut out = Vec::new();
        let wall = |a: DVec3, b: DVec3, drop: f64| Rail {
            top: RAIL,
            a,
            b,
            drop,
            glow: Vec3::ZERO,
            open: false,
        };
        let Some(&first) = self.stations.first() else {
            return out;
        };
        let u0 = first.at.x;
        // The tunnel's walls, from its road to its crown, and its headwalls.
        if let Some([s0, s1]) = self.tunnel {
            let y = |s: f64| self.height_along(s);
            let foot = ROOF - crate::sets::nightline::city::RAIL;
            let n = ((s1 - s0) / 4.0).ceil().max(1.0) as usize;
            for side in [-1.0, 1.0] {
                for i in 0..n {
                    let (a, b) = (
                        s0 + (s1 - s0) * i as f64 / n as f64,
                        s0 + (s1 - s0) * (i + 1) as f64 / n as f64,
                    );
                    let at = |s: f64| DVec2::new(u0 + side * (TUBE + 0.12), s + first.at.y);
                    let r = wall(
                        self.up(at(a), y(a) + foot),
                        self.up(at(b), y(b) + foot),
                        foot + 0.3,
                    );
                    out.push((r, Look::Hidden));
                }
                for s in [s0, s1] {
                    let w = s + first.at.y;
                    let (a, b) = (
                        DVec2::new(u0 + side * TUBE, w),
                        DVec2::new(u0 + side * HEADWALL, w),
                    );
                    let r = wall(self.up(a, y(s) + foot), self.up(b, y(s) + foot), foot + 0.3);
                    out.push((r, Look::Hidden));
                }
            }
        }
        out
    }

    /// Forest on the land within reach of the road: cedars on a loose grid,
    /// clear of the road's banks, of rock and of the land's edge.
    fn plant(&mut self, city: &City) {
        self.trees = self.forest(city);
    }

    /// Sodium lamps along the road, so that the pass shows from the city
    /// at night: every [`LAMP_GAP`] metres, at each hairpin and at each
    /// lay-by, on the road's high side (where no rail stands and the land
    /// is within three metres of the road's height), their heads out over
    /// the lane. None in the tunnel (its own lamps light it) or over the
    /// first metres.
    pub fn lamps(&self, city: &City) -> Vec<Lamp> {
        let mut along: Vec<f64> = (1..)
            .map(|i| f64::from(i) * LAMP_GAP)
            .take_while(|s| *s < self.park + 40.0)
            .collect();
        along.extend(self.pins.iter().map(|p| (p.s[0] + p.s[1]) * 0.5));
        along.extend(
            self.lay_bys_along()
                .iter()
                .map(|(r, _)| (r[0] + r[1]) * 0.5),
        );
        along.sort_by(f64::total_cmp);
        let mut lamps = Vec::new();
        let mut last = f64::MIN;
        for s in along {
            let near_tunnel = self
                .tunnel
                .is_some_and(|[a, b]| s > a - 12.0 && s < b + 12.0);
            if s - last < 18.0 || s < BRIDGE + KERBED + 6.0 || near_tunnel {
                continue;
            }
            let Some(st) = self.station(s) else { continue };
            for side in [1.0, -1.0] {
                let half = st
                    .half
                    .get(usize::from(side > 0.0))
                    .copied()
                    .unwrap_or(HALF);
                let foot = st.at + perp(st.dir) * (side * (half + SHOULDER + 0.6));
                let h = self.terrain(city, foot);
                let railed = !self.rail_cells.round(foot, 1.6).is_empty();
                if (h - st.y).abs() > 3.0 || railed {
                    continue;
                }
                let head = st.at + perp(st.dir) * (side * (half - LAMP_IN));
                lamps.push(Lamp {
                    head: self.up(head, h + LAMP_HEIGHT),
                    foot: self.up(foot, h),
                    colour: SODIUM,
                });
                last = s;
                break;
            }
        }
        lamps
    }

    /// The forest's trees.
    fn forest(&self, city: &City) -> Vec<Lamp> {
        let spacing = 9.0;
        let (lo, hi) = (
            DVec2::new(-EXTENT + 8.0, 8.0),
            DVec2::new(EXTENT - 8.0, DEPTH - 8.0),
        );
        let mut trees = Vec::new();
        let view = self.station(self.park + 26.0).map(|st| st.at);
        let (ni, nj) = (
            ((hi.x - lo.x) / spacing) as usize,
            ((hi.y - lo.y) / spacing) as usize,
        );
        for j in 0..nj {
            for i in 0..ni {
                // (Each spot's tree from the world's seed.)
                let mut draw = Rng::new(seed::cell(city.seed.into(), 0x7ee5, i as i64, j as i64));
                let jitter =
                    DVec2::new(draw.between(-0.5, 0.5), draw.between(-0.5, 0.5)) * (spacing * 0.8);
                let l = lo + DVec2::new(i as f64, j as f64) * spacing + jitter;
                let kerb = self.kerb_local(l);
                // The view from the car park at the top down over the city is kept clear.
                let view = view.is_some_and(|v: DVec2| v.distance(l) < 55.0 && l.y < v.y + 5.0);
                if !(8.0..70.0).contains(&kerb) || view || draw.unit() > 0.75 {
                    continue;
                }
                let h = self.terrain(city, l);
                let e = 1.5;
                let slope = DVec2::new(
                    self.terrain(city, l + DVec2::X * e) - self.terrain(city, l - DVec2::X * e),
                    self.terrain(city, l + DVec2::Y * e) - self.terrain(city, l - DVec2::Y * e),
                ) / (2.0 * e);
                if slope.length() > 0.8 {
                    continue;
                }
                let tall = draw.between(8.0, 15.0);
                trees.push(Lamp {
                    head: self.up(l, h + tall),
                    foot: self.up(l, h),
                    colour: Vec3::ZERO,
                });
            }
        }
        trees
    }

    /// Fog lying in a few places on the hill, low over the road.
    fn mist(&mut self, draw: &mut Rng) {
        let n = self.stations.len();
        for k in 0..3 {
            let i = (n as f64 * (0.3 + 0.2 * k as f64 + draw.between(-0.05, 0.05))) as usize;
            if let Some(st) = self.stations.get(i) {
                self.fogs.push(Fog {
                    centre: self.up(st.at, st.y + 4.0),
                    radius: draw.between(70.0, 120.0),
                });
            }
        }
    }

    // --- what the land is ---

    pub fn in_tunnel(&self, s: f64) -> bool {
        self.tunnel.is_some_and(|[a, b]| s > a && s < b)
    }

    /// The road's centre-line height `s` along it.
    pub fn height_along(&self, s: f64) -> f64 {
        let i = (s / STEP).floor().max(0.0) as usize;
        match (self.stations.get(i), self.stations.get(i + 1)) {
            (Some(a), Some(b)) => a.y + (b.y - a.y) * ((s - a.s) / STEP).clamp(0.0, 1.0),
            (Some(a), None) => a.y,
            _ => 0.0,
        }
    }

    /// The land before the road: the mountainside, meeting the city's
    /// ground (its land and a kerb, as beside a street) at the edge it is
    /// entered by, and easing into the range's heights (the tile's own land
    /// and a kerb, as everywhere on it away from the road) towards the
    /// other three, and past the road's reach (the range's peaks rise
    /// behind the car park at the top).
    fn base_at(&self, city: &City, l: DVec2) -> f64 {
        if self.everywhere {
            return self.base.at(l, 0.0);
        }
        let ground = |l: DVec2| {
            let p = self.frame.world(l);
            city.land(p.x, p.y) + KERB
        };
        let side = self.base.at(l, ground(DVec2::new(l.x, 0.0)));
        let other = (EXTENT - l.x.abs()).min(2.0 * EXTENT - l.y);
        let k = smoothstep(0.0, 1.0, 1.0 - other / MEET).max(smoothstep(
            0.0,
            1.0,
            (l.y - (DEPTH - 60.0)) / 400.0,
        ));
        side + (ground(l) - side) * k
    }

    /// The road as seen from `l`: each of its segments within reach of its banks.
    fn seen(&self, l: DVec2) -> impl Iterator<Item = Seen> + '_ {
        self.seen_by(&self.segments, l)
    }

    /// Each of its segments whose carriageway or banks' foot is near `l`.
    fn seen_close(&self, l: DVec2) -> impl Iterator<Item = Seen> + '_ {
        self.seen_by(&self.close, l)
    }

    fn seen_by<'a>(&'a self, grid: &'a Grid, l: DVec2) -> impl Iterator<Item = Seen> + 'a {
        grid.at(l).iter().filter_map(move |&i| {
            let (a, b) = (
                self.stations.get(i as usize)?,
                self.stations.get(i as usize + 1)?,
            );
            let ab = b.at - a.at;
            let raw = (l - a.at).dot(ab) / ab.length_squared().max(1e-9);
            let t = raw.clamp(0.0, 1.0);
            let q = a.at + ab * t;
            let off = l - q;
            let right = off.dot(perp(ab)) >= 0.0;
            let k = usize::from(right);
            let half = |st: &Station| st.half.get(k).copied().unwrap_or(HALF);
            Some(Seen {
                d: off.length(),
                s: a.s + (b.s - a.s) * t,
                line: a.s + (b.s - a.s) * raw,
                y: a.y + (b.y - a.y) * t,
                // Past a segment's end, no wider than the road is there:
                // where it widens, the wider part does not reach back.
                half: (half(a) + (half(b) - half(a)) * t)
                    .min(self.half_at(a.s + (b.s - a.s) * raw, k)),
            })
        })
    }

    /// The road's height at `l` (a place `seen` sees `s` along it, `y` up
    /// there): near the city it eases from the city's own ground to the
    /// road's line over its first twenty metres past the bridge.
    fn road_y(&self, city: &City, l: DVec2, c: &Seen) -> f64 {
        if self.everywhere || c.s > BRIDGE + 24.0 {
            return c.y;
        }
        let p = self.frame.world(l);
        let ground = city.land(p.x, p.y);
        ground + (c.y - ground) * smoothstep(0.0, 1.0, (c.s - BRIDGE) / 20.0)
    }

    /// The road's surface where `c` sees it: level across, out over its gutters
    /// (covered, flush with the road) to its shoulders.
    fn profile(&self, city: &City, l: DVec2, c: &Seen) -> f64 {
        self.road_y(city, l, c)
    }

    /// The land's own height at `l` and the road's surface there if it is
    /// on it, in one look along the road near `l`. The land: the road where
    /// it is on it (not through the ridge), worked out; elsewhere the field
    /// of heights made of [`Mountain::exact`], eased into from the road's
    /// shoulder over the foot of the banks. The road: in the tunnel its
    /// floor, over the channel the bridge, elsewhere out to its shoulders.
    fn look(&self, city: &City, l: DVec2) -> (f64, Option<f64>) {
        // The nearest part of the road whose land it is, and how far off
        // its carriageway `l` is; the nearest part that is a surface here.
        let mut land: Option<(f64, Seen)> = None;
        let mut on_land: Option<Seen> = None;
        let mut road: Option<Seen> = None;
        for c in self.seen_close(l) {
            let tunnel = self.in_tunnel(c.line);
            let out = c.d - c.half;
            if !tunnel && land.as_ref().is_none_or(|(o, _)| out < *o) {
                land = Some((out, c));
            }
            if !tunnel && out <= SHOULDER && on_land.as_ref().is_none_or(|r| c.d < r.d) {
                on_land = Some(c);
            }
            let on = if tunnel { c.d <= TUBE } else { out <= SHOULDER };
            if on && road.as_ref().is_none_or(|r| c.d < r.d) {
                road = Some(c);
            }
        }
        let road = road.map(|c| self.profile(city, l, &c));
        let mut ground = match (on_land, land) {
            (Some(c), _) => self.profile(city, l, &c),
            (None, near) => match self.field_at(l) {
                None => self.exact(city, l),
                Some(field) => match near {
                    Some((out, c)) if out < SHOULDER + BAND => {
                        let k = smoothstep(0.0, 1.0, (out - SHOULDER) / BAND);
                        self.road_y(city, l, &c) * (1.0 - k) + field * k
                    }
                    _ => field,
                },
            },
        };
        // Over its first metres, where it runs on from the city's street,
        // the road has the street's kerbs and the ground beside it is the
        // pavement's (as the city's is, across the edge).
        if let Some((out, c)) = land
            && !self.everywhere
            && out > 0.0
            && c.s < BRIDGE + KERBED
        {
            let k = 1.0 - smoothstep(0.0, 1.0, (c.s - BRIDGE) / KERBED);
            let street = self.road_y(city, l, &c) + KERB * smoothstep(0.0, 1.0, out / FACE);
            ground += (street - ground) * k;
        }
        (ground, road)
    }

    fn terrain(&self, city: &City, l: DVec2) -> f64 {
        self.look(city, l).0
    }

    /// The field's height at `l`, between its four nearest heights.
    fn field_at(&self, l: DVec2) -> Option<f64> {
        let [nx, nz] = self.field_n;
        let f = (l - self.lo) / FIELD;
        let (i, j) = (f.x.floor(), f.y.floor());
        if i < 0.0 || j < 0.0 || i + 1.0 >= nx as f64 || j + 1.0 >= nz as f64 {
            return None;
        }
        let (i, j) = (i as usize, j as usize);
        let at = |i: usize, j: usize| self.field.get(j * nx + i).map(|h| f64::from(*h));
        let (a, b, c, d) = (at(i, j)?, at(i + 1, j)?, at(i, j + 1)?, at(i + 1, j + 1)?);
        let (u, v) = (f.x - i as f64, f.y - j as f64);
        Some(a + (b - a) * u + (c - a) * v + (a + d - b - c) * u * v)
    }

    /// The field of the land's heights, worked out row by row on a few threads.
    fn sow(&mut self, city: &City) {
        let nx = ((self.hi.x - self.lo.x) / FIELD).ceil() as usize + 1;
        let nz = ((self.hi.y - self.lo.y) / FIELD).ceil() as usize + 1;
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get().min(4));
        let rows: Vec<usize> = (0..nz).collect();
        let per = rows.len().div_ceil(threads).max(1);
        let me = &*self;
        let parts: Vec<Vec<f32>> = std::thread::scope(|s| {
            let handles: Vec<_> = rows
                .chunks(per)
                .map(|part| {
                    s.spawn(move || {
                        part.iter()
                            .flat_map(|&j| {
                                (0..nx).map(move |i| {
                                    let l = me.lo + DVec2::new(i as f64, j as f64) * FIELD;
                                    me.exact(city, l) as f32
                                })
                            })
                            .collect::<Vec<f32>>()
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().unwrap_or_default())
                .collect()
        });
        self.field = parts.concat();
        self.field_n = if self.field.len() == nx * nz {
            [nx, nz]
        } else {
            [0, 0]
        };
    }

    /// The land's own height at `l`, worked out: the hill, the road where it
    /// is on it (not through the ridge), the banks between.
    fn exact(&self, city: &City, l: DVec2) -> f64 {
        let h0 = self.base_at(city, l);
        let (mut num, mut den) = (0.0, 0.0);
        let mut road: Option<(f64, f64)> = None;
        for c in self.seen(l) {
            if self.in_tunnel(c.line) {
                continue;
            }
            let out = c.d - c.half;
            if out <= SHOULDER {
                if road.is_none_or(|(d, _)| c.d < d) {
                    road = Some((c.d, self.profile(city, l, &c)));
                }
                continue;
            }
            let x = out - SHOULDER;
            let y = self.road_y(city, l, &c);
            let reach = if h0 > y {
                3.0 + 0.5 * (h0 - y)
            } else {
                2.0 + 1.1 * (y - h0)
            }
            .min(REACH);
            if x >= reach {
                continue;
            }
            let u = 1.0 - smoothstep(0.0, 1.0, x / reach);
            let v = u * u / (x * x + 1e-6);
            num += v * u * (y - h0);
            den += v;
        }
        match road {
            Some((_, h)) => h,
            None if den > 0.0 => h0 + num / den,
            None => h0,
        }
    }

    /// The ground at `p` (x, z): what stands highest there (over the
    /// tunnel, the hill).
    pub fn ground(&self, city: &City, p: DVec2) -> f64 {
        self.look(city, self.frame.local(p)).0
    }

    /// The ground at `p`, and the road there if one is (over it, or in a
    /// tunnel under it).
    pub fn layers(&self, city: &City, p: DVec2) -> (f64, Option<f64>) {
        self.look(city, self.frame.local(p))
    }

    /// The carriageway's half width `s` along the road on side `k` (0 left).
    fn half_at(&self, s: f64, k: usize) -> f64 {
        let i = (s / STEP).floor().max(0.0) as usize;
        let half = |st: &Station| st.half.get(k).copied().unwrap_or(HALF);
        match (self.stations.get(i), self.stations.get(i + 1)) {
            (Some(a), Some(b)) => {
                half(a) + (half(b) - half(a)) * ((s - a.s) / STEP).clamp(0.0, 1.0)
            }
            _ => self.stations.last().map_or(HALF, half),
        }
    }

    /// The part of the road nearest `l`, if any is near.
    fn nearest(&self, l: DVec2) -> Option<Seen> {
        self.seen_close(l).min_by(|a, b| a.d.total_cmp(&b.d))
    }

    fn kerb_local(&self, l: DVec2) -> f64 {
        self.seen(l).map(|c| c.d - c.half).fold(100.0, f64::min)
    }

    /// How far `p` is off the road's carriageway (negative: on it), where
    /// the land is this mountain's.
    pub fn kerb(&self, p: DVec2) -> f64 {
        self.kerb_local(self.frame.local(p))
    }

    // --- places on the road ---

    /// The station `s` along the road, eased between its neighbours.
    pub fn station(&self, s: f64) -> Option<Station> {
        let i = (s / STEP).floor().max(0.0) as usize;
        let a = *self.stations.get(i)?;
        let Some(b) = self.stations.get(i + 1) else {
            return Some(a);
        };
        let t = ((s - a.s) / STEP).clamp(0.0, 1.0);
        Some(Station {
            at: a.at.lerp(b.at, t),
            dir: a.dir.lerp(b.dir, t).normalize_or(a.dir),
            s,
            y: a.y + (b.y - a.y) * t,
            ..a
        })
    }

    /// The road's surface `s` along it and `across` to the right of its centre line.
    #[cfg(test)]
    pub fn lane(&self, city: &City, s: f64, across: f64) -> Option<DVec3> {
        let st = self.station(s)?;
        let l = st.at + perp(st.dir) * across;
        let c = Seen {
            d: across.abs(),
            s,
            line: s,
            y: st.y,
            half: HALF,
        };
        Some(self.up(l, self.road_y(city, l, &c)))
    }

    /// The road's bends other than hairpins, in order: where each begins and
    /// ends along the road, and how far it turns (radians; above 0 to the right).
    pub fn bends(&self) -> Vec<([f64; 2], f64)> {
        let mut bends: Vec<([f64; 2], f64)> = Vec::new();
        let mut run: Option<([f64; 2], f64)> = None;
        for st in &self.stations {
            let way = if st.bend.abs() < 1e-4 || st.bend.abs() > 1.0 / (PIN + 8.0) {
                0.0
            } else {
                st.bend.signum()
            };
            match run {
                Some((mut at, turn)) if way != 0.0 && way == turn.signum() => {
                    at[1] = st.s;
                    run = Some((at, turn + st.bend * STEP));
                }
                _ => {
                    if let Some(r) = run.take() {
                        bends.push(r);
                    }
                    if way != 0.0 {
                        run = Some(([st.s, st.s], st.bend * STEP));
                    }
                }
            }
        }
        bends.extend(run);
        bends
    }

    /// The S-bends: a bend each way, each turning at least [`S_TURN`], the
    /// second beginning within [`S_GAP`] of the first's end. Where along the
    /// road each begins and ends.
    pub fn s_bends(&self) -> Vec<[f64; 2]> {
        let bends = self.bends();
        bends
            .windows(2)
            .filter_map(|w| {
                let [(a, ta), (b, tb)] = w else { return None };
                (ta * tb < 0.0 && ta.abs() >= S_TURN && tb.abs() >= S_TURN && b[0] - a[1] <= S_GAP)
                    .then_some([a[0], b[1]])
            })
            .collect()
    }

    /// The lay-bys: stretches where the carriageway is at least
    /// [`LAY_BY_WIDE`] wider on one side, over at least [`LAY_BY_LONG`]
    /// (outside the car park). Where along the road, and the side (0 left).
    pub fn lay_bys_along(&self) -> Vec<([f64; 2], usize)> {
        let mut out = Vec::new();
        for k in [0, 1] {
            let mut from: Option<f64> = None;
            let mut last = 0.0;
            for st in self.stations.iter().filter(|st| !st.park) {
                let wide = st
                    .half
                    .get(k)
                    .is_some_and(|h| *h >= HALF + LAY_BY_WIDE - 1e-6);
                match (wide, from) {
                    (true, None) => from = Some(st.s),
                    (false, Some(f)) => {
                        if last - f >= LAY_BY_LONG {
                            out.push(([f, last], k));
                        }
                        from = None;
                    }
                    _ => {}
                }
                last = st.s;
            }
        }
        out.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
        out
    }

}

