//! The chop sentence: four bars said as call, answer, a borrowed beat and
//! an ending, every slice a struck one of a take.

use super::take::{Reel, SLICES};
use crate::pattern::score::Mark;
use seed::Rng;

/// The bar's place in its four-bar sentence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    Call,
    Answer,
    Borrowed,
    Ending,
}

impl Clause {
    pub fn of(bar_in_section: i64) -> Clause {
        match bar_in_section.rem_euclid(4) {
            0 => Clause::Call,
            1 => Clause::Answer,
            2 => Clause::Borrowed,
            _ => Clause::Ending,
        }
    }
}

/// A take's bar, slice by slice, as recorded.
fn straight(reel: &Reel, take: usize, bar: i64) -> Vec<usize> {
    (0..SLICES).map(|i| reel.slice(take, bar, i)).collect()
}

/// The take's struck slices of one mark.
fn struck(reel: &Reel, take: usize, mark: Mark) -> Vec<usize> {
    reel.struck
        .get(take)
        .map(|s| s.iter().filter(|x| x.1 == mark).map(|x| x.0).collect())
        .unwrap_or_default()
}

/// The ground of one bar: `heat` (0 to 1) sets how far it is recut.
/// The bar `nth` of its section is read from the take that leads the
/// section, `lead`, bar for bar; the borrowed beat from another take.
pub fn sentence(
    reel: &Reel,
    (clause, nth, lead): (Clause, i64, usize),
    heat: f32,
    rng: &mut Rng,
) -> Vec<usize> {
    let call = lead % reel.takes.max(1);
    let other = (call + 1 + rng.below(reel.takes.max(2) - 1)) % reel.takes.max(1);
    let kicks = struck(reel, call, Mark::Kick);
    let snares = struck(reel, call, Mark::Snare);
    match clause {
        Clause::Call => straight(reel, call, nth),
        Clause::Answer => {
            let mut g = straight(reel, call, nth);
            // the answer recuts its second half onto struck slices
            for i in (SLICES / 2..SLICES).step_by(2) {
                if rng.chance(heat * 0.6)
                    && let (Some(slot), Some(&k)) = (g.get_mut(i), rng.pick(&kicks))
                {
                    *slot = k;
                }
            }
            g
        }
        Clause::Borrowed => straight(reel, other, nth),
        Clause::Ending => {
            let mut g = straight(reel, call, nth);
            let fill = SLICES - if heat > 0.7 { 8 } else { 4 };
            for i in fill..SLICES {
                if let (Some(slot), Some(&s)) = (g.get_mut(i), rng.pick(&snares)) {
                    *slot = s;
                }
            }
            g
        }
    }
}
