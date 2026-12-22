//! A sandpile on the sixteen sixteenths of a bar, shaking what is played.
//!
//! Each bar drops one grain on a song's driving place. A place that holds
//! its fill (4 on the two strong beats, 3 elsewhere) topples: a grain to the
//! place an eighth on, one a dotted eighth on, one across the half bar; what
//! goes past the bar line is gone. So tension gathers for bars and is let go
//! at once, when nobody said it would be. (Abelian: in whatever order the
//! places topple, the bar comes out the same.)
//!
//! It writes no notes. In an avalanche what is sounding is struck again
//! where the pile gives way; the bar after it, spent, holds one note.

use super::music::{Event, Music, What};
use crate::pattern::time::{Q, Refused};
use synth::instruments::node::Drum;

/// Sixteen sixteenth-note positions in a 4/4 bar.
pub const STEPS: usize = 16;

/// Metrical capacities: beat 1 (step 0) and the half-time snare (step 8) hold
/// 4 grains before toppling; all other sixteenths hold 3.
pub const CAP: [u32; STEPS] = [4, 3, 3, 3, 3, 3, 3, 3, 4, 3, 3, 3, 3, 3, 3, 3];

/// Burn-in drops before bar 0 so every song starts on the recurrent attractor.
const BURN_IN: usize = 24;

/// Maximum bar index evaluated (guards against adversarial page inputs).
const MAX_BAR: u64 = 4_096;

/// Defensive upper bound on relaxation sweeps (the M-matrix always terminates
/// in far fewer sweeps).
const MAX_SWEEPS: usize = 512;

/// One relaxed bar of the metrical sandpile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bar {
    pub heights: [u32; STEPS],
    pub topples: [u32; STEPS],
    pub avalanche: u32,
    pub drained: u32,
    pub mass: u32,
}

/// A note or rest emitted for a bass voice, in exact sixteenths of a bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BassNote {
    /// Scale degree (`None` for a rest).
    pub degree: Option<i64>,
    /// Length in sixteenths (`4` = one beat, `16` = one full bar).
    pub sixteenths: i64,
    pub hard: bool,
    /// Semitone glide over the note's second half (`0` = none).
    pub bend: i64,
}

/// Relax `heights` using a caller-specified sweep order; returns `(topples, drained)`.
/// Because the metrical sandpile is Abelian, any permutation of `0..STEPS`
/// produces identical final `heights`, `topples`, and `drained`.
pub fn relax_with_order(heights: &mut [u32; STEPS], order: &[usize]) -> ([u32; STEPS], u32) {
    let mut topples = [0u32; STEPS];
    let mut drained = 0u32;
    for _ in 0..MAX_SWEEPS {
        let mut changed = false;
        for &site in order {
            let Some(&cap) = CAP.get(site) else {
                continue;
            };
            let h = heights.get(site).copied().unwrap_or(0);
            if h < cap {
                continue;
            }
            let k = h / cap;
            if let Some(slot) = heights.get_mut(site) {
                *slot = h % cap;
            }
            if let Some(t) = topples.get_mut(site) {
                *t = t.saturating_add(k);
            }
            if let Some(dst) = heights.get_mut(site + 2) {
                *dst = dst.saturating_add(k);
            } else {
                drained = drained.saturating_add(k);
            }
            if let Some(dst) = heights.get_mut(site + 3) {
                *dst = dst.saturating_add(k);
            } else {
                drained = drained.saturating_add(k);
            }
            let bridge = (site + 8) % STEPS;
            if let Some(dst) = heights.get_mut(bridge) {
                *dst = dst.saturating_add(k);
            }
            // Anchor sites (0 and 8) have cap 4 and 3 outgoing edges: 1 grain
            // per topple drains directly into the anchor sink.
            if cap > 3 {
                drained = drained.saturating_add(k.saturating_mul(cap - 3));
            }
            changed = true;
        }
        if !changed {
            break;
        }
    }
    (topples, drained)
}

const CANONICAL_ORDER: [usize; STEPS] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

/// Relax `heights` in canonical step order; returns `(topples, drained)`.
pub fn relax(heights: &mut [u32; STEPS]) -> ([u32; STEPS], u32) {
    relax_with_order(heights, &CANONICAL_ORDER)
}

/// Drop one grain onto `drive % STEPS`, relax, and return the resulting bar.
pub fn step(heights: &mut [u32; STEPS], drive: usize) -> Bar {
    let site = drive % STEPS;
    if let Some(slot) = heights.get_mut(site) {
        *slot = slot.saturating_add(1);
    }
    let (topples, drained) = relax(heights);
    let avalanche = topples.iter().copied().sum();
    let mass = heights.iter().copied().sum();
    Bar {
        heights: *heights,
        topples,
        avalanche,
        drained,
        mass,
    }
}

/// Deterministic initial heights for `(seed, drive)`, warmed onto the
/// recurrent attractor by [`BURN_IN`] drops.
pub fn init(seed: u64, drive: usize) -> [u32; STEPS] {
    let mut heights = [0u32; STEPS];
    for (i, slot) in heights.iter_mut().enumerate() {
        let cap = CAP.get(i).copied().unwrap_or(3).max(1);
        let draw = seed::mix(seed ^ 0x5A1D_911E, (i as u64).wrapping_add(1));
        *slot = (draw % u64::from(cap)) as u32;
    }
    for _ in 0..BURN_IN {
        let _ = step(&mut heights, drive);
    }
    heights
}

/// Evaluate bar `bar` (0-indexed) of the deterministic sandpile trajectory
/// starting from `(seed, drive)`.
pub fn at(seed: u64, drive: usize, bar: u64) -> Bar {
    let mut heights = init(seed, drive);
    let steps = bar.min(MAX_BAR);
    let mut last = step(&mut heights, drive);
    for _ in 0..steps {
        last = step(&mut heights, drive);
    }
    last
}

/// Topples that make a bar an avalanche.
pub const AVALANCHE: u32 = 4;

/// What the pile does to a bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tremor {
    /// It gathers: the bar is as written.
    Still,
    /// It gives way at these places, so many times each.
    Break(Vec<(usize, u32)>),
    /// The bar after.
    Spent,
}

/// Bar `bar` of the song whose pile is `(seed, drive)`. Where in the bar a
/// place of the pile lies is the song's own.
pub fn tremor(seed: u64, drive: usize, bar: u64) -> Tremor {
    let now = at(seed, drive, bar);
    if now.avalanche >= AVALANCHE {
        let turn = (seed::mix(seed, 0x7EA) % STEPS as u64) as usize;
        let mut places: Vec<(usize, u32)> = (now.topples.iter().enumerate())
            .filter(|(_, n)| **n > 0)
            .map(|(i, n)| ((i + turn) % STEPS, *n))
            .collect();
        places.sort_unstable();
        Tremor::Break(places)
    } else if bar > 0 && at(seed, drive, bar - 1).avalanche >= AVALANCHE {
        Tremor::Spent
    } else {
        Tremor::Still
    }
}

/// `m`, begun at bar `first` of the song, shaken bar by bar.
pub fn shake(m: &Music, first: u64, seed: u64, drive: usize) -> Result<Music, Refused> {
    let bars = -Q::ZERO.minus(m.len.0)?.floor();
    let mut out = Music::rest(m.len.0);
    out.told.clone_from(&m.told);
    for k in 0..bars {
        let (from, to) = (Q::bars(k), Q::bars(k + 1).min(m.len.0));
        let mut here: Vec<Event> = (m.events.iter())
            .filter(|e| e.at >= from && e.at < to)
            .cloned()
            .collect();
        here.sort_by_key(|e| e.at);
        match tremor(seed, drive, first + k as u64) {
            Tremor::Still => out.events.append(&mut here),
            Tremor::Break(places) => {
                struck(&mut here, from, to, &places)?;
                out.events.append(&mut here);
            }
            Tremor::Spent => {
                spent(&mut here, from, to)?;
                out.events.append(&mut here);
            }
        }
    }
    out.events.sort_by_key(|e| e.at);
    Ok(out)
}

/// Notes held over a place that gives way are struck again there, and the
/// kick with them, never closer than an eighth.
fn struck(bar: &mut Vec<Event>, from: Q, to: Q, places: &[(usize, u32)]) -> Result<(), Refused> {
    let eighth = Q::sixteenths(2);
    let mut more = Vec::new();
    for e in bar.iter_mut() {
        let What::Note { .. } = e.what else {
            continue;
        };
        let end = e.at.plus(e.len)?;
        let mut starts = vec![(e.at, 0)];
        for (place, times) in places {
            let at = from.plus(Q::sixteenths(*place as i64))?;
            let last = starts.last().map_or(e.at, |s| s.0);
            if at >= last.plus(eighth)? && at.plus(eighth)? <= end && at < to {
                starts.push((at, *times));
            }
        }
        let whole = e.clone();
        for (i, (at, times)) in starts.iter().enumerate() {
            let next = starts.get(i + 1).map_or(end, |s| s.0);
            let mut piece = Event {
                at: *at,
                len: next.minus(*at)?,
                ..whole.clone()
            };
            if let What::Note {
                vel, accent, bend, ..
            } = &mut piece.what
            {
                if *times > 1 {
                    (*vel, *accent) = ((*vel * 1.2).min(1.0), true);
                }
                if i + 1 < starts.len() {
                    *bend = 0.0;
                }
            }
            if i == 0 {
                *e = piece;
            } else {
                more.push(piece);
            }
        }
    }
    let kick = |e: &&Event| {
        matches!(
            e.what,
            What::Hit {
                drum: Drum::Kick,
                ..
            }
        )
    };
    if let Some(kick) = bar.iter().find(kick).cloned() {
        let mut taken: Vec<Q> = (bar.iter())
            .filter(|e| {
                matches!(
                    e.what,
                    What::Hit {
                        drum: Drum::Kick | Drum::Snare | Drum::Clap,
                        ..
                    }
                )
            })
            .map(|e| e.at)
            .collect();
        for (place, _) in places {
            let at = from.plus(Q::sixteenths(*place as i64))?;
            let mut free = at < to;
            for t in &taken {
                free &= t.plus(eighth)? <= at || at.plus(eighth)? <= *t;
            }
            if free {
                taken.push(at);
                more.push(Event { at, ..kick.clone() });
            }
        }
    }
    bar.append(&mut more);
    Ok(())
}

/// All that is left is what began the bar, held through it, and the snare.
fn spent(bar: &mut Vec<Event>, from: Q, to: Q) -> Result<(), Refused> {
    let beat = from.plus(Q::ratio::<1, 4>())?;
    let first = (bar.iter())
        .filter(|e| matches!(e.what, What::Note { .. }))
        .map(|e| e.at)
        .min();
    bar.retain(|e| match e.what {
        What::Note { .. } => Some(e.at) == first,
        What::Hit { drum, .. } => {
            matches!(drum, Drum::Snare | Drum::Clap) || (drum == Drum::Kick && e.at < beat)
        }
        _ => true,
    });
    for e in bar.iter_mut() {
        if matches!(e.what, What::Note { .. }) {
            e.len = e.len.max(to.minus(e.at)?);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_it_topples_in_does_not_matter_and_no_grain_is_made() {
        for seed in 0..40 {
            for drive in [1, 2, 3, 5, 6, 11] {
                let mut a = init(seed, drive);
                a[drive] += 3;
                let (mut b, before) = (a, a.iter().sum::<u32>());
                let back: Vec<usize> = (0..STEPS).rev().collect();
                let (up, lost) = relax(&mut a);
                assert_eq!((up, lost), relax_with_order(&mut b, &back));
                assert_eq!(a, b);
                assert_eq!(a.iter().sum::<u32>() + lost, before);
                assert!(a.iter().zip(CAP).all(|(h, cap)| *h < cap));
            }
        }
    }

    /// Tension: whether the bars before an avalanche hold more grains than
    /// the bar after it, on average.
    fn gathers(bars: &[(bool, u32)]) -> bool {
        let mean = |off: isize| {
            let at: Vec<f64> = (bars.iter().enumerate())
                .filter(|(_, b)| b.0)
                .filter_map(|(i, _)| bars.get(i.checked_add_signed(off)?))
                .map(|b| f64::from(b.1))
                .collect();
            at.iter().sum::<f64>() / at.len().max(1) as f64
        };
        mean(-1) > mean(0) + 1.0
    }

    #[test]
    fn it_breaks_because_of_what_it_held() {
        for seed in 0..30 {
            let real: Vec<(bool, u32)> = (0..200)
                .map(|k| at(seed, 3, k))
                .map(|b| (b.avalanche >= AVALANCHE, b.mass))
                .collect();
            let n = real.iter().filter(|b| b.0).count();
            assert!((10..=80).contains(&n), "{seed}: {n} avalanches in 200 bars");
            assert!(gathers(&real), "{seed}");
            // As many, dealt anywhere: nothing had gathered.
            let dealt: Vec<(bool, u32)> = (real.iter().enumerate())
                .map(|(i, b)| (real[(i * 73 + 41) % 200].0, b.1))
                .collect();
            assert!(!gathers(&dealt), "{seed}");
        }
    }

    #[test]
    fn songs_break_in_different_places() {
        let mut first = std::collections::BTreeSet::new();
        for seed in 0..60 {
            let place = (0..60).find_map(|k| match tremor(seed, 3, k) {
                Tremor::Break(p) => p.first().map(|p| p.0),
                _ => None,
            });
            first.insert(place);
        }
        assert!(first.len() >= 6, "{first:?}");
    }
}
