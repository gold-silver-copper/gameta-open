//! What is built into the ground of a tile: the pads sites stand on and
//! the roads graded in. Each holds the ground to its own level where it
//! is, and lets it return to the land beside it at a walkable grade.

use super::roads::{Road, near_stretch};
use super::{Land, Place, Site, TILE, Tile, tile_min, tile_of};
use glam::{Vec2, Vec3};
use std::sync::Arc;

const BIN: f32 = 64.0;
const BINS: usize = (TILE / BIN) as usize;
/// No pad shapes ground further from its footprint than this, no road from its edge.
const PAD_REACH: f32 = 100.0;
const ROAD_REACH: f32 = 64.0;
/// A road's level is held this far beyond its edge: with it every
/// lattice point of the mesh under the road's middle line is level.
const SHOULDER: f32 = 1.5;
/// Roads within this of one another's strips share the ground between them.
const MEET: f32 = 8.0;

/// What the ground at a point has been made into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Land,
    Road,
    Lane,
    Pad(Place),
}

/// A bridge's deck: its middle line (top of the deck) and half its width.
#[derive(Clone, Debug)]
pub struct Deck {
    pub line: Vec<Vec3>,
    pub half: f32,
}

#[derive(Default, Clone)]
struct Bin {
    pads: Vec<u16>,
    /// Road and stretch.
    stretches: Vec<(u16, u16)>,
}

pub struct Works {
    min: Vec2,
    /// Every site that could matter in the tile (its own and its neighbours'), in a fixed order.
    pub sites: Vec<Site>,
    /// Every road and lane likewise.
    pub roads: Vec<Arc<Road>>,
    /// The decks of the bridges whose middle is in the tile.
    pub decks: Vec<Deck>,
    bins: Vec<Bin>,
}

/// How far ground `e` metres outside something may differ from its
/// level: `slack`, more with distance at `skirt`, and beyond `free`
/// soon anything at all.
fn give(slack: f32, skirt: f32, e: f32, free: f32) -> f32 {
    slack + skirt * e + 0.2 * (e - free).max(0.0).powi(2)
}

impl Works {
    pub fn new(land: &Land, tile: Tile) -> Works {
        let min = tile_min(tile);
        let mut roads = land.roads_about(tile, 1);
        let mut sites: Vec<Site> = Vec::new();
        for dj in -1..=1 {
            for di in -1..=1 {
                let t = (tile.0 + di, tile.1 + dj);
                sites.extend(land.town(t));
                let local = land.local(t);
                sites.extend(local.sites.iter());
                roads.extend(local.lanes.iter().cloned());
            }
        }
        // The same order whichever tile lists them: ground is shaped by each in turn.
        roads.sort_by_key(|r| r.key());
        sites.sort_by_key(|s| (s.at.x.to_bits(), s.at.y.to_bits(), s.seed));

        let mut bins = vec![Bin::default(); BINS * BINS];
        let mut each = |lo: Vec2, hi: Vec2, f: &mut dyn FnMut(Vec2, &mut Bin)| {
            let (lo, hi) = (((lo - min) / BIN).floor(), ((hi - min) / BIN).floor());
            if hi.x < 0.0 || hi.y < 0.0 {
                return;
            }
            for by in lo.y.max(0.0) as usize..=(hi.y as usize).min(BINS - 1) {
                for bx in lo.x.max(0.0) as usize..=(hi.x as usize).min(BINS - 1) {
                    if let Some(bin) = bins.get_mut(by * BINS + bx) {
                        f(min + (Vec2::new(bx as f32, by as f32) + 0.5) * BIN, bin);
                    }
                }
            }
        };
        let corner = BIN * 0.7072;
        for (s, k) in sites.iter().zip(0u16..) {
            if !s.padded() {
                continue;
            }
            let reach = Vec2::splat(s.radius() + PAD_REACH);
            each(s.at - reach, s.at + reach, &mut |centre, bin| {
                if s.outside(centre) <= PAD_REACH + corner {
                    bin.pads.push(k);
                }
            });
        }
        for (r, k) in roads.iter().zip(0u16..) {
            let reach = r.half + SHOULDER + ROAD_REACH;
            for ((a, b), n) in r.stretches().zip(0u16..) {
                each(
                    a.0.min(b.0) - Vec2::splat(reach),
                    a.0.max(b.0) + Vec2::splat(reach),
                    &mut |centre, bin| {
                        if near_stretch(centre, a, b).0 <= reach + corner {
                            bin.stretches.push((k, n));
                        }
                    },
                );
            }
        }

        let mut decks = Vec::new();
        for r in &roads {
            for c in r.crossings.iter().filter(|c| c.bridge) {
                let line: Vec<Vec3> = r
                    .pts
                    .iter()
                    .zip(&r.level)
                    .skip(c.from)
                    .take(c.to - c.from + 1)
                    .map(|(p, &l)| Vec3::new(p.x, l, p.y))
                    .collect();
                let mid = line.get(line.len() / 2).copied().unwrap_or(Vec3::ZERO);
                if tile_of(Vec2::new(mid.x, mid.z)) == tile && line.len() >= 2 {
                    decks.push(Deck { line, half: r.half });
                }
            }
        }
        Works {
            min,
            sites,
            roads,
            decks,
            bins,
        }
    }

    /// Ground of height `h` at `p` (a point of this tile) with the pads
    /// and roads near it worked in.
    pub fn apply(&self, p: Vec2, mut h: f32) -> (f32, Surface) {
        let b = ((p - self.min) / BIN).floor();
        let (bx, by) = (
            (b.x.max(0.0) as usize).min(BINS - 1),
            (b.y.max(0.0) as usize).min(BINS - 1),
        );
        let mut surface = Surface::Land;
        let Some(bin) = self.bins.get(by * BINS + bx) else {
            return (h, surface);
        };
        for &k in &bin.pads {
            let Some(s) = self.sites.get(k as usize) else {
                continue;
            };
            let e = s.outside(p);
            if e < PAD_REACH {
                let may = give(s.slack, s.skirt, e, 60.0);
                let level = s.level_at(p);
                h = level + (h - level).clamp(-may, may);
                if e <= 0.0 {
                    surface = Surface::Pad(s.place);
                }
            }
        }
        // Each road by its nearest stretch.
        let mut near: [Option<(u16, f32, f32)>; 8] = [None; 8];
        let mut on: Option<(u16, f32, f32)> = None;
        let mut keep = |on: Option<(u16, f32, f32)>| {
            if let Some(slot) = near.iter_mut().find(|s| s.is_none()) {
                *slot = on;
            }
        };
        for &(k, n) in &bin.stretches {
            if on.is_some_and(|(was, _, _)| was != k) {
                keep(on.take());
            }
            let Some(r) = self.roads.get(k as usize) else {
                continue;
            };
            let n = n as usize;
            let (Some(&a), Some(&b), Some(&la), Some(&lb)) = (
                r.pts.get(n),
                r.pts.get(n + 1),
                r.level.get(n),
                r.level.get(n + 1),
            ) else {
                continue;
            };
            let (d, level) = near_stretch(p, (a, la), (b, lb));
            if on.is_none_or(|(_, best, _)| d < best) {
                on = Some((k, d, level));
            }
        }
        keep(on);
        // How far `p` is beyond each road's held strip, and the road's level there.
        let beside = near.iter().flatten().filter_map(|&(k, d, level)| {
            let r = self.roads.get(k as usize)?;
            let e = (d - r.half - SHOULDER).max(0.0);
            (e < ROAD_REACH).then_some((r, d, e, level))
        });
        // On a road, or within 8 m of its strip, the ground is the
        // road's level; where roads run together or meet, a level
        // between theirs, so the ground is one surface under them all.
        let (mut weight, mut mean, mut may) = (0.0, 0.0, f32::INFINITY);
        for (r, d, e, level) in beside.clone() {
            let w = (1.0 - e / MEET).max(0.0).powi(2);
            if w > 0.0 {
                weight += w;
                mean += w * level;
                may = may.min(give(0.0, 0.5, e, 40.0));
                if d <= r.half {
                    surface = if r.lane { Surface::Lane } else { Surface::Road };
                }
            }
        }
        if weight > 0.0 {
            let level = mean / weight;
            h = level + (h - level).clamp(-may, may);
        }
        // Further off, each road's sides slope back to the land.
        for (_, _, e, level) in beside.filter(|&(_, _, e, _)| e >= MEET) {
            let may = give(0.0, 0.5, e, 40.0);
            h = level + (h - level).clamp(-may, may);
        }
        (h, surface)
    }
}
