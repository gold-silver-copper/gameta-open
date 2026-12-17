//! What is built into the ground: pads that things stand on, and ribbons
//! (roads, lanes) graded in. Each holds the ground to its own level where
//! it is, and lets it return to the land beside it at a walkable grade.
//!
//! A work holds the ground within `may` of its level, `may` growing with
//! the distance `e` outside it: `slack + skirt * e`, and past a distance
//! the land is free again soon (`+ 0.2 (e - free)²`). The ground keeps its
//! own shape inside that cone. Pads are worked in first, in their order,
//! then the ribbons: on a ribbon, or within [`Grading::meet`] of its held
//! strip, the ground is held to the ribbon's level (where ribbons run
//! together or meet, to a level between theirs, so the ground is one
//! surface under them all); further off, each ribbon's sides slope back to
//! the land. The same works in the same order give the same ground, from
//! any piece of the world.

use glam::Vec2;
use crate::plane::{Bins, Rect};
use std::sync::Arc;

/// A piece of ground held to a level.
pub trait Pad {
    /// How far `p` is outside it (0 or less inside).
    fn edge(&self, p: Vec2) -> f32;
    /// The level the ground is held to at `p`.
    fn level(&self, p: Vec2) -> f32;
    /// How far the ground inside may differ from the level.
    fn slack(&self) -> f32;
    /// The steepest the ground returns to the land outside.
    fn skirt(&self) -> f32;
    /// The box round it.
    fn bounds(&self) -> Rect;
}

/// A road or lane: its middle line, a level at each point of it, and half
/// its width.
pub trait Ribbon {
    fn points(&self) -> &[Vec2];
    fn levels(&self) -> &[f32];
    fn half(&self) -> f32;
}

impl<T: Ribbon + ?Sized> Ribbon for Arc<T> {
    fn points(&self) -> &[Vec2] {
        (**self).points()
    }
    fn levels(&self) -> &[f32] {
        (**self).levels()
    }
    fn half(&self) -> f32 {
        (**self).half()
    }
}

/// How the game grades its works in: distances in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grading {
    /// No pad shapes ground further from its footprint than this.
    pub pad_reach: f32,
    /// Past this from a pad the land is soon free again.
    pub pad_free: f32,
    /// No ribbon shapes ground further from its held strip than this.
    pub ribbon_reach: f32,
    /// Past this from a ribbon's strip the land is soon free again.
    pub ribbon_free: f32,
    /// How steeply a ribbon's sides return to the land.
    pub ribbon_skirt: f32,
    /// A ribbon's level is held this far beyond its edge.
    pub shoulder: f32,
    /// Ribbons within this of one another's strips share the ground between them.
    pub meet: f32,
}

/// What the ground at a point has been made into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    Land,
    /// The pad of this number.
    Pad(usize),
    /// The ribbon of this number, between its edges.
    Ribbon(usize),
}

/// The works of a piece of the world, filed by the ground they shape.
pub struct Works<P, R> {
    grading: Grading,
    pads: Vec<P>,
    ribbons: Vec<R>,
    pad_bins: Bins,
    /// Every ribbon's stretches, as (ribbon, stretch), in order.
    stretches: Vec<(usize, usize)>,
    /// The stretches by the ground they shape, as numbers into `stretches`.
    stretch_bins: Bins,
}

/// How far ground `e` metres outside a work may differ from its level.
fn give(slack: f32, skirt: f32, e: f32, free: f32) -> f32 {
    slack + skirt * e + 0.2 * (e - free).max(0.0).powi(2)
}

/// The ground `h` held within `may` of `level`: a `may` below 0, or not a
/// number (a game's slack, say), holds it to the level itself.
fn hold(h: f32, level: f32, may: f32) -> f32 {
    let may = may.max(0.0);
    level + (h - level).clamp(-may, may)
}

/// How far `p` is from the stretch `a`-`b`, and the level there (the ends'
/// levels, in between by how far along it the nearest point is).
fn on_stretch(p: Vec2, (a, la): (Vec2, f32), (b, lb): (Vec2, f32)) -> (f32, f32) {
    let t = crate::plane::along(p, a, b);
    (p.distance(a + (b - a) * t), la + (lb - la) * t)
}

impl<P: Pad, R: Ribbon> Works<P, R> {
    /// The works that shape ground in `area`, filed in bins of `bin` metres.
    /// Their order is the order the ground is shaped in: give the same works
    /// in the same order wherever they are asked for.
    pub fn new(
        area: Rect,
        bin: f32,
        grading: Grading,
        pads: Vec<P>,
        ribbons: Vec<R>,
    ) -> Works<P, R> {
        let mut pad_bins = Bins::new(area, bin);
        for (k, pad) in pads.iter().enumerate() {
            pad_bins.add(pad.bounds().grown(grading.pad_reach), k as u32);
        }
        let mut stretch_bins = Bins::new(area, bin);
        let mut stretches = Vec::new();
        for (k, r) in ribbons.iter().enumerate() {
            let reach = r.half() + grading.shoulder + grading.ribbon_reach;
            for (n, w) in r.points().windows(2).enumerate() {
                if let (Some(&a), Some(&b)) = (w.first(), w.get(1))
                    && let Some(b) = Rect::of([a, b])
                    && let Ok(id) = u32::try_from(stretches.len())
                {
                    stretch_bins.add(b.grown(reach), id);
                    stretches.push((k, n));
                }
            }
        }
        Works {
            grading,
            pads,
            ribbons,
            pad_bins,
            stretches,
            stretch_bins,
        }
    }

    pub fn pads(&self) -> &[P] {
        &self.pads
    }

    pub fn ribbons(&self) -> &[R] {
        &self.ribbons
    }

    /// Ground of height `h` at `p` with the works near it worked in, and
    /// what the ground there is made into.
    pub fn apply(&self, p: Vec2, mut h: f32) -> (f32, On) {
        let g = &self.grading;
        let mut on = On::Land;
        for &k in self.pad_bins.at(p) {
            let Some(pad) = self.pads.get(k as usize) else {
                continue;
            };
            let e = pad.edge(p).max(0.0);
            if e < g.pad_reach {
                h = hold(
                    h,
                    pad.level(p),
                    give(pad.slack(), pad.skirt(), e, g.pad_free),
                );
                if pad.edge(p) <= 0.0 {
                    on = On::Pad(k as usize);
                }
            }
        }
        // Each ribbon by its nearest stretch, those within reach, in their order.
        let mut near: Vec<(usize, f32, f32)> = Vec::new();
        for &id in self.stretch_bins.at(p) {
            let Some(&(k, n)) = self.stretches.get(id as usize) else {
                continue;
            };
            let Some(r) = self.ribbons.get(k) else {
                continue;
            };
            let (pts, lv) = (r.points(), r.levels());
            let (Some(&a), Some(&b), Some(&la), Some(&lb)) =
                (pts.get(n), pts.get(n + 1), lv.get(n), lv.get(n + 1))
            else {
                continue;
            };
            let (d, level) = on_stretch(p, (a, la), (b, lb));
            match near.last_mut() {
                Some(last) if last.0 == k => {
                    if d < last.1 {
                        *last = (k, d, level);
                    }
                }
                _ => near.push((k, d, level)),
            }
        }
        // How far `p` is beyond each ribbon's held strip.
        let beside: Vec<(usize, f32, f32, f32)> = near
            .into_iter()
            .filter_map(|(k, d, level)| {
                let r = self.ribbons.get(k)?;
                let e = (d - r.half() - g.shoulder).max(0.0);
                (e < g.ribbon_reach).then_some((k, d, e, level))
            })
            .collect();
        let (mut weight, mut mean, mut may) = (0.0, 0.0, f32::INFINITY);
        for &(k, d, e, level) in &beside {
            let w = (1.0 - e / g.meet).max(0.0).powi(2);
            if w > 0.0 {
                weight += w;
                mean += w * level;
                may = may.min(give(0.0, g.ribbon_skirt, e, g.ribbon_free));
                if self.ribbons.get(k).is_some_and(|r| d <= r.half()) {
                    on = On::Ribbon(k);
                }
            }
        }
        if weight > 0.0 {
            h = hold(h, mean / weight, may);
        }
        for &(_, _, e, level) in beside.iter().filter(|b| b.2 >= g.meet) {
            h = hold(h, level, give(0.0, g.ribbon_skirt, e, g.ribbon_free));
        }
        (h, on)
    }
}
