//! Water: where it runs, at what level, how wide, and how it shapes the
//! ground beside it.
//!
//! A lattice of points 256 m apart (rows offset like bricks, so no two
//! drains can cross) each drains to its lowest neighbour. How much
//! drains through a point is counted only up to [`CAP`] points, which
//! makes it exact from the points within [`CAP`] steps: a tile works its
//! water out from a window that much wider than itself, and two tiles
//! get the same rivers where they overlap. The capped count never falls
//! downstream, so a river never thins or stops short of its lake or the sea.

use super::relief::{self, SEA};
use super::{TILE, Tile, WADE, tile_min};
use glam::Vec2;
use seed::Noise;
use seed::num::smoothstep;
use ::world::terrain::drain::{Basin, Drain, Lattice, Node};

/// Metres between the lattice's points.
pub const NODE: f32 = 256.0;
const ROW: f32 = NODE * 0.866_025_4;
/// The most the count of points draining through one is counted to.
pub const CAP: u32 = 20;
/// A river runs where at least this many points drain through.
pub const RIVER: u32 = 5;
/// A bridge is wanted from this flow up; below it a ford will do.
pub const BRIDGE: f32 = 9.0;
/// No river shapes ground further from itself than this.
const REACH: f32 = 560.0;
const BIN: f32 = 128.0;
const BINS: usize = (TILE / BIN) as usize;
/// Crags stand one to a square of this side, at most.
const CRAG: f32 = 640.0;

/// A straight stretch of a river's course, or a lake (`a == b`, `ha` its radius).
#[derive(Clone, Copy, Debug)]
pub struct Reach {
    pub a: Vec2,
    pub b: Vec2,
    /// The water's level at `a` and at `b` (never higher at `b`).
    pub wa: f32,
    pub wb: f32,
    /// Half the water's width at `a` and at `b`.
    pub ha: f32,
    pub hb: f32,
    /// How many lattice points drain through (5 to [`CAP`]).
    pub flow: f32,
    pub lake: bool,
}

impl Reach {
    /// Metres fallen per metre run.
    pub fn fall(&self) -> f32 {
        let run = self.a.distance(self.b);
        if run > 1.0 {
            (self.wa - self.wb) / run
        } else {
            0.0
        }
    }

    /// Where on the stretch is nearest to `p`: how far its middle line
    /// is, the level there and half the width there.
    fn near(&self, p: Vec2) -> (f32, f32, f32) {
        let ab = self.b - self.a;
        let t = if ab.length_squared() > 1e-6 {
            ((p - self.a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (
            p.distance(self.a + ab * t),
            self.wa + (self.wb - self.wa) * t,
            self.ha + (self.hb - self.ha) * t,
        )
    }

    /// How far from its edge this stretch still flattens the hills.
    fn valley(&self) -> f32 {
        40.0 + 23.0 * self.flow
    }
}

/// How deep the water is in mid-stream.
fn depth(flow: f32, lake: bool) -> f32 {
    if lake {
        WADE
    } else {
        (0.25 + 0.035 * flow).min(WADE)
    }
}

/// How many points must drain together for a river to run where the
/// broad land is `z` high: [`RIVER`], and more the higher into the
/// mountain country, where at last none runs (more than [`CAP`]). Never
/// more downstream, where the land is lower and the count no less: a
/// river that has begun runs on.
fn spring(z: f32) -> u32 {
    RIVER + ((CAP + 1 - RIVER) as f32 * smoothstep(160.0, 190.0, z)) as u32
}

/// How far a river has cut below the broad land.
fn cut(flow: u32) -> f32 {
    1.0 + 0.25 * flow as f32
}

/// Half a river's width.
fn half(flow: u32) -> f32 {
    0.8 + 0.45 * flow as f32
}

/// What the water near a point does to it.
#[derive(Clone, Copy, Debug)]
pub struct Wet {
    /// 0 at a river, 1 where no river flattens the hills.
    pub mask: f32,
    lo: f32,
    up: f32,
    /// The bed of the river or lake the point is in (else inf).
    bed: f32,
    /// The level of the river or lake the point is in (else -inf).
    pub level: f32,
    /// The level of the river or lake within 3 m (else -inf): for the water's sheet at its edge.
    pub shore: f32,
    /// Metres to the nearest river's or lake's edge (negative inside; inf when none is near).
    pub edge: f32,
    /// Of that nearest water: its flow, whether it is a lake, its fall, its level.
    pub flow: f32,
    pub lake: bool,
    pub fall: f32,
    pub beside: f32,
}

impl Wet {
    /// The highest the ground may stand here for the banks of the water near it.
    pub fn bank(&self) -> f32 {
        self.up
    }

    const DRY: Wet = Wet {
        mask: 1.0,
        lo: f32::NEG_INFINITY,
        up: f32::INFINITY,
        bed: f32::INFINITY,
        level: f32::NEG_INFINITY,
        shore: f32::NEG_INFINITY,
        edge: f32::INFINITY,
        flow: 0.0,
        lake: false,
        fall: 0.0,
        beside: f32::NEG_INFINITY,
    };

    fn take(&mut self, seed: u64, r: &Reach, p: Vec2) {
        let (d, w, mut hw) = r.near(p);
        if r.lake {
            hw *= 1.0 + 0.22 * Noise::value(seed ^ 0x1A4E, 0).at(p.x / 140.0, p.y / 140.0);
        }
        let e = d - hw;
        if e <= 0.0 {
            let bed = w - depth(r.flow, r.lake) * (1.0 - (d / hw.max(0.1)).powi(2));
            self.lo = self.lo.max(bed);
            self.up = self.up.min(bed);
            self.bed = self.bed.min(bed);
            self.level = self.level.max(w);
        } else {
            // A bank: the ground rises from the water at 0.35 at most,
            // and falls away from it very gently if at all (where the
            // land is lower than its river, the river runs on a broad
            // low rise of its own silt, not on a dyke); never more
            // gently than the river itself falls, or the rise of a
            // steep stream would stand over its own water further down.
            // Out in the sea a river has no banks at all.
            if w > SEA + 0.05 {
                let ebb = (1.5 * r.fall()).max(0.03);
                self.lo = self
                    .lo
                    .max(w + (0.35 * e).min(0.5) - ebb * (e - 2.0).max(0.0));
            }
            self.up = self.up.min(w + 0.35 * e);
        }
        if e <= 3.0 {
            self.shore = self.shore.max(w);
        }
        if e < self.edge {
            self.edge = e;
            self.flow = r.flow;
            self.lake = r.lake;
            self.fall = r.fall();
            self.beside = w;
        }
        self.mask = self.mask.min(smoothstep(0.0, r.valley(), e - 6.0));
    }
}

/// The ground at `p` before water has cut it: the broad land, its
/// hills pressed flat towards rivers and coasts, small unevenness.
pub fn natural(seed: u64, p: Vec2, wet: &Wet) -> f32 {
    let b = relief::base(seed, p);
    b + (relief::hills(seed, p) + relief::mountains(seed, p, b))
        * wet.mask
        * smoothstep(0.0, 14.0, b)
        + relief::detail(seed, p) * (0.35 + 0.65 * wet.mask)
}

/// Ground `h` with the banks of the water near it shaped. Water wins
/// over what is built: a road's level is kept under its banks when it
/// is laid out, so this cuts nothing off a road.
pub fn banks(h: f32, wet: &Wet) -> f32 {
    h.max(wet.lo).min(wet.up)
}

/// Ground `h` (its banks shaped) with the beds of its rivers and
/// lakes cut and no water deeper than a wader stands in: the
/// height, and the level of the water standing over it (-inf when dry).
pub fn finish(h: f32, wet: &Wet) -> (f32, f32) {
    let h = h.min(wet.bed);
    let level = if h < SEA {
        wet.level.max(SEA)
    } else {
        wet.level
    };
    if level > h {
        (h.max(level - WADE), level)
    } else {
        (h, f32::NEG_INFINITY)
    }
}

/// A crag: a patch of ground lifted bodily, with upright sides and one
/// ramp up.
#[derive(Clone, Copy, Debug)]
pub struct Crag {
    pub at: Vec2,
    r0: f32,
    phase: [f32; 2],
    /// How far its top stands over the ground it was lifted from.
    pub rise: f32,
    /// The way from the middle to the ramp's foot (a unit).
    pub towards: Vec2,
    /// The ramp's foot, on the crag's edge, and the ground's height there.
    pub foot: Vec2,
    foot_h: f32,
}

impl Crag {
    fn radius(&self, d: Vec2) -> f32 {
        let a = d.y.atan2(d.x);
        self.r0
            * (1.0
                + 0.22 * (3.0 * a + self.phase[0]).sin()
                + 0.12 * (5.0 * a + self.phase[1]).sin())
    }

    pub fn contains(&self, p: Vec2) -> bool {
        let d = p - self.at;
        d.length_squared() < (self.r0 * 1.4).powi(2) && d.length() <= self.radius(d)
    }

    /// The lifted ground at `p` (inside), given the ground `h` it is lifted from.
    pub fn lift(&self, p: Vec2, h: f32) -> f32 {
        let ramp = self.foot_h + STAIR * (self.foot - p).dot(self.towards);
        h.max((h + self.rise).min(ramp))
    }

    /// The middle of its top: where a castle stands.
    pub fn top(&self) -> Vec2 {
        self.at - self.towards * (self.r0 * 0.15)
    }

    /// The smallest radius of its top.
    pub fn room(&self) -> f32 {
        self.r0 * 0.66
    }
}

/// The grade of a crag's ramp: the steepest way anything is asked to climb.
pub const STAIR: f32 = 0.32;

/// A place on a river's course worth knowing: a lattice point with water through it.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub at: Vec2,
    pub flow: f32,
    pub level: f32,
    /// How many rivers come in here.
    pub joins: usize,
    pub lake: bool,
}

/// One tile's water: every stretch that shapes ground in the tile, sorted
/// into squares, its crags and its spots.
pub struct Waters {
    seed: u64,
    min: Vec2,
    pub reaches: Vec<Reach>,
    bins: Vec<Vec<u32>>,
    pub crags: Vec<Crag>,
    pub spots: Vec<Spot>,
}

/// The lattice the water runs on: points [`NODE`] apart, each moved up to
/// 42 m each way.
fn lattice(seed: u64) -> Lattice {
    Lattice::new(seed, 0x0D0E, NODE, 42.0 / NODE)
}

/// The land as the water sees it: the broad relief, kept out of the hills.
struct Land {
    seed: u64,
}

impl Basin for Land {
    fn height(&self, at: Vec2) -> f32 {
        relief::base(self.seed, at)
    }

    fn lean(&self, at: Vec2) -> f32 {
        relief::hills(self.seed, at) + relief::mountains(self.seed, at, self.height(at))
    }

    /// The one it falls most to, but swayed by chance and kept out of the
    /// hills, so streams wander, meet and run between the hills rather than
    /// side by side straight down the broad slope.
    fn pull(&self, from: &Node, to: &Node, k: usize) -> f32 {
        let chance = seed::unit(seed::cell(self.seed, 0xF10E, from.i * 8 + k as i32, from.j));
        (from.z - to.z) + 6.0 * chance - 0.25 * to.lean
    }

    /// The sea's points drain nowhere.
    fn runs(&self, node: &Node) -> bool {
        node.z >= SEA
    }
}

fn scan_all(seed: u64, reaches: &[Reach], p: Vec2) -> Wet {
    let mut wet = Wet::DRY;
    for r in reaches {
        let (d, _, hw) = r.near(p);
        if d - hw * 1.3 < r.valley() + 6.0 {
            wet.take(seed, r, p);
        }
    }
    wet
}

impl Waters {
    pub fn new(seed: u64, tile: Tile) -> Waters {
        let min = tile_min(tile);
        let max = min + Vec2::splat(TILE);
        let pad = REACH + 1.3 * NODE + 200.0;
        let margin = CAP as i32 + 4;
        let i0 = ((min.x - pad) / NODE).floor() as i32 - 1 - margin;
        let i1 = ((max.x + pad) / NODE).ceil() as i32 + 1 + margin;
        let j0 = ((min.y - pad) / ROW).floor() as i32 - 1 - margin;
        let j1 = ((max.y + pad) / ROW).ceil() as i32 + 1 + margin;
        let w = (i1 - i0 + 1) as usize;
        let index = |i: i32, j: i32| {
            (i >= i0 && i <= i1 && j >= j0 && j <= j1)
                .then(|| (j - j0) as usize * w + (i - i0) as usize)
        };
        let cells = || (j0..=j1).flat_map(|j| (i0..=i1).map(move |i| (i, j)));

        // Each point of land drains to a lower neighbour, if one is lower,
        // and so much drains through it (see `Land`).
        let basin = Land { seed };
        let mut drain = Drain::new(lattice(seed), CAP, 2 * w * (j1 - j0 + 1) as usize);
        let nodes: Vec<Node> = cells().map(|(i, j)| drain.node(&basin, i, j)).collect();
        let at: Vec<Vec2> = nodes.iter().map(|n| n.at).collect();
        let high: Vec<f32> = nodes.iter().map(|n| n.z).collect();
        let height = |k: usize| high.get(k).copied().unwrap_or(f32::MAX);
        let down: Vec<Option<usize>> = cells()
            .map(|(i, j)| drain.down(&basin, i, j).and_then(|(di, dj)| index(di, dj)))
            .collect();
        // How much drains through each, worked out only where it is read:
        // the points that make reaches (`exact` in from the window's edge),
        // the ones beside them and the inflows of the lakes they run to (two
        // steps further out). The rest count as springs and are never read.
        let read = CAP as i32 + 1;
        let flow: Vec<u32> = cells()
            .map(|(i, j)| {
                let inside = i - i0 >= read && i1 - i >= read && j - j0 >= read && j1 - j >= read;
                if inside { drain.flow(&basin, i, j) } else { 1 }
            })
            .collect();
        // The rivers that come in to each, highest first.
        let mut kids: Vec<Vec<usize>> = vec![Vec::new(); high.len()];
        let mut order: Vec<usize> = (0..high.len()).collect();
        order.sort_by(|&a, &b| height(b).total_cmp(&height(a)).then(a.cmp(&b)));
        for &k in &order {
            if flow.get(k).copied().unwrap_or(1) >= spring(height(k))
                && let Some(list) = down.get(k).copied().flatten().and_then(|d| kids.get_mut(d))
            {
                list.push(k);
            }
        }
        let flow_of = |k: usize| flow.get(k).copied().unwrap_or(1);
        let pos = |k: usize| at.get(k).copied().unwrap_or(Vec2::ZERO);
        let level = |k: usize| (height(k) - cut(flow_of(k))).max(SEA);
        let sink = |k: usize| down.get(k).copied().flatten().is_none();
        let lake_radius = |k: usize| {
            let rivers = kids.get(k).map_or(0, Vec::len) as f32;
            (30.0 + 8.0 * flow_of(k) as f32 + 30.0 * rivers).min(280.0)
        };

        let mut reaches: Vec<Reach> = Vec::new();
        let mut spots = Vec::new();
        let exact = CAP as i32 + 3;
        for ((i, j), k) in cells().zip(0usize..) {
            let whole = i - i0 >= exact && i1 - i >= exact && j - j0 >= exact && j1 - j >= exact;
            let f = flow_of(k);
            if !whole || height(k) < SEA || f < spring(height(k)) {
                continue;
            }
            let (p, wn, hn) = (pos(k), level(k), half(f));
            let inflows = kids.get(k).map_or(0, Vec::len);
            if p.cmpge(min).all() && p.cmplt(max).all() {
                spots.push(Spot {
                    at: p,
                    flow: f as f32,
                    level: wn,
                    joins: inflows,
                    lake: sink(k),
                });
            }
            let Some(d) = down.get(k).copied().flatten() else {
                // A hollow with no way out: a lake.
                reaches.push(Reach {
                    a: p,
                    b: p,
                    wa: wn,
                    wb: wn,
                    ha: lake_radius(k),
                    hb: lake_radius(k),
                    flow: f as f32,
                    lake: true,
                });
                continue;
            };
            let sea = height(d) < SEA;
            let lake = !sea && sink(d);
            let (q, wd) = (pos(d), if sea { SEA } else { level(d) });
            let mid = (p + q) * 0.5;
            let mut wm = (wn + wd) * 0.5;
            if lake && mid.distance(q) < lake_radius(d) {
                wm = wd;
            }
            // From where each river comes in, round the point, to half way on.
            let mut any = false;
            for &c in kids.get(k).into_iter().flatten() {
                any = true;
                let (from, w_in, h_in) =
                    ((pos(c) + p) * 0.5, (level(c) + wn) * 0.5, half(flow_of(c)));
                const N: usize = 6;
                let point = |n: usize| {
                    let t = n as f32 / N as f32;
                    let u = 1.0 - t;
                    (
                        from * (u * u) + p * (2.0 * u * t) + mid * (t * t),
                        w_in + (wm - w_in) * t,
                        h_in + (hn - h_in) * t,
                    )
                };
                for n in 0..N {
                    let ((a, wa, ha), (b, wb, hb)) = (point(n), point(n + 1));
                    reaches.push(Reach {
                        a,
                        b,
                        wa,
                        wb,
                        ha,
                        hb,
                        flow: flow_of(c) as f32 + (f - flow_of(c)) as f32 * (n as f32 / N as f32),
                        lake: false,
                    });
                }
            }
            if !any {
                // A spring.
                reaches.push(Reach {
                    a: p,
                    b: mid,
                    wa: wn,
                    wb: wm,
                    ha: hn * 0.6,
                    hb: hn,
                    flow: f as f32,
                    lake: false,
                });
            }
            if sea {
                // An estuary: down to the sea's level early, widening.
                let turn = mid + (q - mid) * 0.4;
                for (a, b, wa, ha, hb) in [
                    (mid, turn, wm, hn, hn * 1.3),
                    (turn, q, SEA, hn * 1.3, hn * 1.7),
                ] {
                    reaches.push(Reach {
                        a,
                        b,
                        wa,
                        wb: SEA,
                        ha,
                        hb,
                        flow: f as f32,
                        lake: false,
                    });
                }
            } else if lake {
                let far = mid.distance(q);
                let shore = q + (mid - q) * (lake_radius(d) * 0.8 / far.max(1.0)).min(1.0);
                for (a, b, wa) in [(mid, shore, wm), (shore, q, wd)] {
                    reaches.push(Reach {
                        a,
                        b,
                        wa,
                        wb: wd,
                        ha: hn,
                        hb: hn,
                        flow: f as f32,
                        lake: false,
                    });
                }
            }
        }

        // Crags, each a pure matter of its own square and the water near it.
        let mut crags = Vec::new();
        let (c0, c1) = (
            ((min - Vec2::splat(100.0)) / CRAG).floor(),
            ((max + Vec2::splat(100.0)) / CRAG).floor(),
        );
        for cj in c0.y as i32..=c1.y as i32 {
            for ci in c0.x as i32..=c1.x as i32 {
                crags.extend(crag(seed, ci, cj, &reaches));
            }
        }

        // Sort the stretches into the squares they shape ground in.
        let mut bins = vec![Vec::new(); BINS * BINS];
        for (r, k) in reaches.iter().zip(0u32..) {
            let reach = r.ha.max(r.hb) * 1.3 + 6.0 + r.valley() + BIN * 0.7072;
            let lo = ((r.a.min(r.b) - Vec2::splat(reach) - min) / BIN).floor();
            let hi = ((r.a.max(r.b) + Vec2::splat(reach) - min) / BIN).floor();
            for by in lo.y.max(0.0) as usize..=(hi.y.max(-1.0) as usize).min(BINS - 1) {
                for bx in lo.x.max(0.0) as usize..=(hi.x.max(-1.0) as usize).min(BINS - 1) {
                    if hi.x < 0.0 || hi.y < 0.0 {
                        continue;
                    }
                    let centre = min + (Vec2::new(bx as f32, by as f32) + 0.5) * BIN;
                    if r.near(centre).0 <= reach
                        && let Some(bin) = bins.get_mut(by * BINS + bx)
                    {
                        bin.push(k);
                    }
                }
            }
        }
        Waters {
            seed,
            min,
            reaches,
            bins,
            crags,
            spots,
        }
    }

    /// What the water near `p` (a point of this tile) does to it.
    pub fn scan(&self, p: Vec2) -> Wet {
        let b = ((p - self.min) / BIN).floor();
        let (bx, by) = (
            (b.x.max(0.0) as usize).min(BINS - 1),
            (b.y.max(0.0) as usize).min(BINS - 1),
        );
        let mut wet = Wet::DRY;
        for &k in self.bins.get(by * BINS + bx).into_iter().flatten() {
            if let Some(r) = self.reaches.get(k as usize) {
                wet.take(self.seed, r, p);
            }
        }
        wet
    }

    /// The crag `p` is on, if any.
    pub fn crag(&self, p: Vec2) -> Option<&Crag> {
        self.crags.iter().find(|c| c.contains(p))
    }

    /// The ground at `p` with its rivers cut in and nothing built: the
    /// height, the water's level over it (-inf when dry), and the water near.
    pub fn ground0(&self, p: Vec2) -> (f32, f32, Wet) {
        let wet = self.scan(p);
        let (h, level) = finish(banks(natural(self.seed, p, &wet), &wet), &wet);
        (h, level, wet)
    }
}

fn crag(seed: u64, ci: i32, cj: i32, reaches: &[Reach]) -> Option<Crag> {
    let h = seed::cell(seed, 0xC4A6, ci, cj);
    let u = |n: u32| seed::unit(h.rotate_left(n * 11));
    if u(0) > 0.55 {
        return None;
    }
    let at = (Vec2::new(ci as f32, cj as f32) + 0.25 + 0.5 * Vec2::new(u(1), u(2))) * CRAG;
    let b = relief::base(seed, at);
    // (None among the mountains: a crag is a hill country's own height.)
    if relief::rugged(seed, at) < 0.35 || b < 12.0 || relief::alpine(b) > 0.0 {
        return None;
    }
    if scan_all(seed, reaches, at).mask < 0.85 {
        return None;
    }
    // The ramp comes up from the side the ground is highest on: the neck of a spur.
    let rough = |d: Vec2| relief::rough(seed, at + d * 30.0);
    let slope = Vec2::new(
        rough(Vec2::X) - rough(-Vec2::X),
        rough(Vec2::Y) - rough(-Vec2::Y),
    );
    let towards = slope
        .try_normalize()
        .unwrap_or(Vec2::from_angle(u(3) * std::f32::consts::TAU));
    let mut c = Crag {
        at,
        r0: 26.0 + 30.0 * u(4),
        phase: [
            u(5) * std::f32::consts::TAU,
            u(1).mul_add(3.0, u(2)) * std::f32::consts::TAU,
        ],
        rise: 9.0 + 12.0 * u(3),
        towards,
        foot: at,
        foot_h: 0.0,
    };
    c.foot = at + towards * c.radius(towards);
    let wet = scan_all(seed, reaches, c.foot);
    c.foot_h = finish(banks(natural(seed, c.foot, &wet), &wet), &wet).0;
    Some(c)
}
