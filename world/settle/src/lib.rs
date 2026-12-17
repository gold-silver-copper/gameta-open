//! Lots for the world generators: how a game cuts its streets' ground
//! into the plots its buildings stand on.
//!
//! - [`row`]: a line cut into pieces of seeded widths (lots along a street,
//!   or streets along an axis).
//! - [`grid`]: a block cut near its middle, and again, until no lot is
//!   longer than a size, with a gap between lots.
//! - [`rim`]: a ring of lots round a block's rim, each a depth in from its
//!   street and facing it, the yard left in the middle.
//! - [`fit`]: a lot halved, and its halves, until each part is clear by the
//!   game's own rule.
//! - [`overlapping`]: the first two lots that overlap, if any.
//!
//! Lots are rectangles on the ground's axes, in metres (`f64`). Every cut is
//! drawn from the caller's [`seed::Rng`], so the same draws give the same
//! lots. What a game puts on a lot, how wide its streets are, and which
//! blocks it builds on stay the game's: the crate takes sizes, never a look.

use glam::DVec2;
use seed::Rng;
use seed::num::lerp;

/// A rectangle on the ground's axes: its middle, and half its size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub c: DVec2,
    pub h: DVec2,
}

impl Rect {
    /// The rectangle from corner `lo` to corner `hi`.
    pub fn of(lo: DVec2, hi: DVec2) -> Rect {
        Rect {
            c: (lo + hi) * 0.5,
            h: (hi - lo) * 0.5,
        }
    }

    pub fn lo(&self) -> DVec2 {
        self.c - self.h
    }

    pub fn hi(&self) -> DVec2 {
        self.c + self.h
    }

    /// Whether the two share a strip of ground more than `by` metres wide
    /// both ways (touching edges do not; rounding gives some nanometres).
    pub fn overlaps(&self, other: &Rect, by: f64) -> bool {
        let d = (self.c - other.c).abs();
        let reach = self.h + other.h - DVec2::splat(by);
        d.x < reach.x && d.y < reach.y
    }
}

/// Uniform in `lo..hi`, from `rng`.
fn between(rng: &mut Rng, lo: f64, hi: f64) -> f64 {
    lerp(lo, hi, f64::from(rng.unit()))
}

/// (a, b) along x and z, or along z and x.
fn along(x: bool, a: f64, b: f64) -> DVec2 {
    if x {
        DVec2::new(a, b)
    } else {
        DVec2::new(b, a)
    }
}

/// The most lots a single [`row`] or [`grid`] call may emit; larger
/// subdivisions are refused before allocating.
pub const MOST_LOTS: usize = 65_536;

/// The line from `from` to `to` cut into pieces `least..most` long, from
/// `from` on; a piece that would leave less than `least` takes the rest.
/// It stops when no more than `rest` is left (that much may stay uncut; a
/// negative rest is none), or at a piece that would not reach further (of
/// no width, a negative one, NaN, or too small to move so large a start).
/// A line whose pieces would exceed [`MOST_LOTS`] (or non-finite bounds)
/// emits nothing. Each piece is its start and its width.
pub fn row(
    from: f64,
    to: f64,
    (least, most): (f64, f64),
    rest: f64,
    rng: &mut Rng,
) -> Vec<(f64, f64)> {
    if !(from.is_finite()
        && to.is_finite()
        && least.is_finite()
        && most.is_finite()
        && least > 0.0
        && most >= least
        && to > from)
    {
        return Vec::new();
    }
    let count = (to - from) / least;
    if !count.is_finite() || count > MOST_LOTS as f64 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut a = from;
    let keep = rest.max(0.0);
    while to - a > keep && out.len() < MOST_LOTS {
        let mut wide = between(rng, least, most);
        if to - a - wide < least {
            wide = to - a;
        }
        if !wide.is_finite() || wide <= 0.0 || a + wide <= a {
            break;
        }
        out.push((a, wide));
        a += wide;
    }
    out
}

/// `r` cut into lots no longer than `most` a side, `gap` apart: across its
/// longer side near its middle (a seventh of a lot either way), then each
/// half the same way. A block that is not longer than `most` (NaN, or with
/// `most` not above 0) is one lot; a part a gap wider than it leaves none,
/// and a gap under 0 (or NaN) is no gap. A subdivision needing more than
/// [`MOST_LOTS`] lots (or non-finite geometry) emits nothing.
pub fn grid(r: Rect, most: f64, gap: f64, rng: &mut Rng, out: &mut Vec<Rect>) {
    let size = r.h * 2.0;
    if !(r.c.is_finite() && size.is_finite()) {
        return;
    }
    let longer = size.max_element() > most && most > 0.0;
    if !longer {
        if size.min_element() > 0.0 {
            out.push(r);
        }
        return;
    }
    let nx = (size.x / most).ceil().max(1.0);
    let ny = (size.y / most).ceil().max(1.0);
    if !(nx.is_finite() && ny.is_finite() && nx * ny <= MOST_LOTS as f64) {
        return;
    }
    let x = size.x >= size.y;
    let (len, wide) = if x { (size.x, r.h.y) } else { (size.y, r.h.x) };
    let (n, gap) = ((len / most).ceil().max(2.0), gap.max(0.0));
    if !n.is_finite() {
        return;
    }
    let cut = len * ((n * 0.5).floor() / n + between(rng, -0.14, 0.14) / n);
    if !(cut.is_finite() && cut > 0.0 && cut < len) {
        return;
    }
    for (a, b) in [(0.0, cut - gap * 0.5), (cut + gap * 0.5, len)] {
        let span = b - a;
        if !(span.is_finite() && span > 0.0 && span < len) {
            continue;
        }
        let mid = (a + b) * 0.5 - len * 0.5;
        let part = Rect {
            c: r.c + along(x, mid, 0.0),
            h: along(x, span * 0.5, wide),
        };
        grid(part, most, gap, rng, out);
    }
}

/// Lots in a ring round the rim of `r`, each `deep` in from the street and
/// `least..most` wide along it ([`row`], leaving at most 3 m uncut at a
/// corner), with the way each faces. A block too shallow for a yard has
/// one row through it, facing the nearer street.
pub fn rim(r: Rect, (deep, least, most): (f64, f64, f64), rng: &mut Rng) -> Vec<(Rect, DVec2)> {
    let mut out = Vec::new();
    let mut lots = |x: bool, from: f64, to: f64, at: f64, deep: f64, front: DVec2| {
        for (a, wide) in row(from, to, (least, most), 3.0, rng) {
            let rect = Rect {
                c: along(x, a + wide * 0.5, at),
                h: along(x, wide * 0.5, deep * 0.5),
            };
            out.push((rect, front));
        }
    };
    let (lo, hi) = (r.lo(), r.hi());
    if r.h.y * 2.0 < deep * 2.0 + 5.0 {
        lots(true, lo.x, hi.x, r.c.y, r.h.y * 2.0, DVec2::NEG_Y);
    } else if r.h.x * 2.0 < deep * 2.0 + 5.0 {
        lots(false, lo.y, hi.y, r.c.x, r.h.x * 2.0, DVec2::NEG_X);
    } else {
        lots(true, lo.x, hi.x, lo.y + deep * 0.5, deep, DVec2::NEG_Y);
        lots(true, lo.x, hi.x, hi.y - deep * 0.5, deep, DVec2::Y);
        lots(
            false,
            lo.y + deep,
            hi.y - deep,
            lo.x + deep * 0.5,
            deep,
            DVec2::NEG_X,
        );
        lots(
            false,
            lo.y + deep,
            hi.y - deep,
            hi.x - deep * 0.5,
            deep,
            DVec2::X,
        );
    }
    out
}

/// The parts of `r` that `clear` says may be built on: all of it if it is
/// clear, else its halves across its longer side, and theirs, while a part
/// is more than `split` from its middle to its far edge; a part less than
/// `least` from its middle to its near edge is dropped. A lot is halved at
/// most [`HALVINGS`] times over.
pub fn fit(r: Rect, least: f64, split: f64, clear: &impl Fn(Rect) -> bool, out: &mut Vec<Rect>) {
    fit_within(r, least, split, clear, out, HALVINGS);
}

/// How many times over [`fit`] halves a lot at most: a block 200 m a side
/// halved down to 7 m parts takes 10.
pub const HALVINGS: u32 = 20;

fn fit_within(
    r: Rect,
    least: f64,
    split: f64,
    clear: &impl Fn(Rect) -> bool,
    out: &mut Vec<Rect>,
    left: u32,
) {
    if r.h.min_element() < least {
        return;
    }
    if clear(r) {
        out.push(r);
    } else if r.h.max_element() > split && left > 0 {
        let x = r.h.x >= r.h.y;
        let quarter = along(x, if x { r.h.x } else { r.h.y } * 0.5, 0.0);
        let half = r.h - quarter;
        for c in [r.c - quarter, r.c + quarter] {
            fit_within(Rect { c, h: half }, least, split, clear, out, left - 1);
        }
    }
}

/// The first two of `lots` (by their places in it) that share more than
/// `by` metres of ground ([`Rect::overlaps`]), if any: what a test holds to
/// None.
pub fn overlapping(lots: &[Rect], by: f64) -> Option<(usize, usize)> {
    let mut by_x: Vec<usize> = (0..lots.len()).collect();
    let lo = |k: &usize| lots.get(*k).map_or(f64::INFINITY, |r| r.lo().x);
    by_x.sort_by(|a, b| lo(a).total_cmp(&lo(b)));
    let mut found: Option<(usize, usize)> = None;
    for (n, &a) in by_x.iter().enumerate() {
        let Some(ra) = lots.get(a) else { continue };
        for &b in by_x.iter().skip(n + 1) {
            let Some(rb) = lots.get(b) else { continue };
            if rb.lo().x >= ra.hi().x - by {
                break;
            }
            if ra.overlaps(rb, by) {
                let pair = (a.min(b), a.max(b));
                found = Some(found.map_or(pair, |f| f.min(pair)));
            }
        }
    }
    found
}
