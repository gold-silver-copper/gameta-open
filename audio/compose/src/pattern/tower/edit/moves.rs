//! The editor's moves: each a play on the tape and the gesture it
//! publishes to the band. How many a bar follows the section's heat.

use super::take::SLICES;
use crate::pattern::lane::Gesture;
use crate::pattern::score::{Edit, Play};
use seed::Rng;

/// A move the editor can make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Stutter,
    Roll,
    Reverse,
    Stop,
    Gate,
    Cut,
    Barrage,
    /// A stutter of a reversed slice: one move inside another.
    Nest,
    /// A piece of three sixteenths struck every three.
    Threes,
    /// The span's first sixteenths round and round.
    Loop,
    /// Played a fourth down.
    Repitch,
    /// Stretched in grains.
    Smear,
}

impl Move {
    /// Its length in sixteenths, the play's edits and what the band hears.
    pub fn shape(self) -> (u32, Vec<Edit>, Gesture) {
        let strike = |n, ratio| Edit::Strike {
            n,
            ratio,
            fall: 0.0,
        };
        match self {
            Move::Stutter => (2, vec![strike(4, None)], Gesture::Stutter { strokes: 4 }),
            Move::Roll => (
                4,
                vec![Edit::Strike {
                    n: 8,
                    ratio: Some(0.8),
                    fall: -0.5,
                }],
                Gesture::Roll { strokes: 8 },
            ),
            Move::Reverse => (2, vec![Edit::Reverse], Gesture::Reverse),
            Move::Stop => (4, vec![Edit::Brake(2.0)], Gesture::Stop),
            Move::Gate => (
                4,
                vec![Edit::Gate {
                    cells: 8,
                    mask: 0b1011_0101,
                }],
                Gesture::Gate {
                    cells: 8,
                    mask: 0b1011_0101,
                },
            ),
            Move::Cut => (2, vec![Edit::Rest], Gesture::Cut),
            Move::Barrage => (4, vec![Edit::Rest], Gesture::Barrage),
            Move::Threes => (6, vec![strike(2, None)], Gesture::Threes),
            Move::Loop => (4, vec![strike(4, Some(1.0))], Gesture::Loop),
            Move::Repitch => (2, vec![Edit::Pitch(-5.0)], Gesture::Repitch { by: -5.0 }),
            Move::Smear => (2, vec![Edit::Smear], Gesture::Smear),
            Move::Nest => (
                4,
                vec![Edit::Reverse, strike(3, Some(0.85))],
                Gesture::Stutter { strokes: 3 },
            ),
        }
    }
}

/// A move placed in a bar: its play and its gesture over sixteenths.
pub struct Placed {
    pub play: Play,
    pub what: Gesture,
}

/// Whether a move's edits leave the tape sounding, so another can work
/// inside it.
fn open(edits: &[Edit]) -> bool {
    !edits
        .iter()
        .any(|e| matches!(e, Edit::Rest | Edit::Brake(_)))
}

/// The moves of one bar: about `heat * per_bar` of them, drawn by
/// `weights`, never overlapping, kept off the downbeat; with chance
/// `nest` each sounding move takes a second sounding one inside it.
pub fn bar(
    heat: f32,
    per_bar: f32,
    nest: f32,
    weights: &[(Move, f32)],
    rng: &mut Rng,
) -> Vec<Placed> {
    let want = (heat * per_bar + rng.range(-0.5, 0.5)).round().max(0.0) as usize;
    let w: Vec<f32> = weights.iter().map(|x| x.1).collect();
    let mut taken = [false; SLICES];
    let mut out = Vec::new();
    for _ in 0..want * 3 {
        if out.len() >= want {
            break;
        }
        let Some(m) = rng.weighted(&w).and_then(|i| weights.get(i)).map(|x| x.0) else {
            break;
        };
        let (steps, mut edits, what) = m.shape();
        if open(&edits)
            && rng.chance(nest)
            && let Some(inner) = rng.weighted(&w).and_then(|i| weights.get(i))
        {
            let (_, more, _) = inner.0.shape();
            // a nest composes moves of different kinds; a second strike
            // or gate would only replace the first
            let kind = std::mem::discriminant::<Edit>;
            let apart = more
                .iter()
                .all(|m| edits.iter().all(|e| kind(e) != kind(m)));
            if open(&more) && apart {
                edits.extend(more);
            }
        }
        let at = 2 * (1 + rng.below(SLICES / 2 - 1)) as u32;
        let Some(cells) = taken.get_mut(at as usize..(at + steps) as usize) else {
            continue;
        };
        if cells.iter().any(|t| *t) {
            continue;
        }
        cells.fill(true);
        out.push(Placed {
            play: Play {
                step: at,
                steps,
                edits,
            },
            what,
        });
    }
    out.sort_by_key(|p| p.play.step);
    out
}
