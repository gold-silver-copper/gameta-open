//! What a section stands on: the chords sounding under it, bar by bar.
//!
//! A note does not know its chord while it is written: it may yet be turned
//! round, mirrored, delayed or slowed. So its pitch is settled last, when
//! what plays it is given it and the moment it sounds is known. Whatever
//! was done to a tune on the way, it is on the chord it is heard with.

use super::music::{Event, Music, What};
use crate::pattern::time::{Q, Refused};
use crate::pattern::tower::Scale;

/// A chord: from when, its pitch classes, and its root's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chord {
    pub at: Q,
    pub tones: u16,
    pub root: i32,
}

impl Chord {
    pub const fn has_class(self, class: i32) -> bool {
        has(self.tones, class)
    }

    pub fn has(self, pitch: f32) -> bool {
        self.has_class(class(pitch))
    }
}

const NAMES: [&str; 12] = [
    "c", "c#", "d", "eb", "e", "f", "f#", "g", "ab", "a", "bb", "b",
];

/// A pitch by its name (`eb5`).
pub fn name(pitch: i32) -> String {
    let class = usize::try_from(pitch.rem_euclid(12)).unwrap_or(0);
    let name = NAMES.get(class).copied().unwrap_or_default();
    format!("{name}{}", pitch.div_euclid(12) - 1)
}

impl std::fmt::Display for Chord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let class = usize::try_from(self.root.rem_euclid(12)).unwrap_or(0);
        let on = |up: i32| self.has_class(self.root + up);
        let kind = match (on(3), on(4), on(7)) {
            (_, true, true) => "",
            (true, false, true) => "m",
            (true, false, false) => "dim",
            (false, true, false) => "aug",
            _ => "?",
        };
        write!(f, "{}{kind}", NAMES.get(class).copied().unwrap_or_default())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ground {
    /// The song's bar it begins at.
    pub from: Q,
    pub chords: Vec<Chord>,
    /// The key's pitch classes.
    pub key: u16,
}

fn class(pitch: f32) -> i32 {
    (pitch.round() as i32).rem_euclid(12)
}

const fn has(tones: u16, class: i32) -> bool {
    tones & (1 << class.rem_euclid(12)) != 0
}

impl Ground {
    /// The chords `m` plays, from bar `from` of the song on. A bare fifth
    /// has the third its key gives it.
    pub fn of(m: &Music, from: Q, key: i32, mode: Scale) -> Ground {
        let key = mode.pitch_classes(key);
        let mut starts: Vec<Q> = (m.events.iter())
            .filter(|e| matches!(e.what, What::Note { .. }))
            .map(|e| e.at)
            .collect();
        starts.sort();
        starts.dedup();
        let mut chords: Vec<Chord> = Vec::new();
        for at in starts {
            let mut all: Vec<f32> = (m.events.iter())
                .filter(|e| e.at <= at && e.at.plus(e.len).is_ok_and(|end| end > at))
                .filter_map(|e| match e.what {
                    What::Note { pitch, .. } => Some(pitch),
                    _ => None,
                })
                .collect();
            all.sort_by(f32::total_cmp);
            let Some(root) = all.first().map(|p| class(*p)) else {
                continue;
            };
            let mut tones = all.iter().fold(0u16, |t, p| t | 1 << class(*p));
            if tones.count_ones() < 3 {
                let third = [3, 4].into_iter().find(|t| has(key, root + t));
                tones |= 1 << (root + third.unwrap_or(3)).rem_euclid(12);
            }
            chords.push(Chord { at, tones, root });
        }
        Ground { from, chords, key }
    }

    /// The chord at bar `t` of the song.
    pub fn at(&self, t: Q) -> Option<Chord> {
        let t = t.minus(self.from).ok()?;
        (self.chords.iter().rev())
            .find(|c| c.at <= t)
            .or_else(|| self.chords.first())
            .copied()
    }

    /// Whether a note leans on its chord: it falls on a strong beat and is
    /// not short, or it is held, or meant.
    pub fn leans(at: Q, e: &Event) -> bool {
        let What::Note { accent, .. } = e.what else {
            return false;
        };
        let within = at.minus(Q::bars(at.floor())).unwrap_or(Q::ZERO);
        let strong = within == Q::ZERO || within == Q::ratio::<1, 2>();
        accent || e.len >= Q::ratio::<1, 2>() || (strong && e.len >= Q::ratio::<1, 4>())
    }

    /// `m`, begun at bar `now` of the song, on these chords: what leans goes
    /// to its chord's nearest note, what passes to the key's; and it goes on
    /// rising where it rose.
    pub fn settle(&self, m: &mut Music, now: Q) -> Result<(), Refused> {
        let mut order: Vec<usize> = (0..m.events.len()).collect();
        order.sort_by_key(|i| m.events.get(*i).map(|e| e.at));
        // (The last note: as it was written, and where it went.)
        let mut last: Option<(f32, f32)> = None;
        for i in order {
            let Some(e) = m.events.get_mut(i) else {
                continue;
            };
            let at = now.plus(e.at)?;
            let leans = Ground::leans(at, e);
            let (What::Note { pitch, .. }, Some(chord)) = (&mut e.what, self.at(at)) else {
                continue;
            };
            let was = *pitch;
            let tones = if leans {
                chord.tones
            } else {
                self.key | chord.tones
            };
            if !has(tones, class(was)) {
                *pitch = nearest(was, tones, last);
            }
            last = Some((was, *pitch));
        }
        Ok(())
    }
}

/// The note of `tones` nearest `was`; of two as near, the one that goes the
/// way the tune did.
fn nearest(was: f32, tones: u16, last: Option<(f32, f32)>) -> f32 {
    let up = last.is_none_or(|(before, _)| was >= before);
    let from = last.map_or(was, |l| l.1);
    for d in 1..=6 {
        let d = d as f32;
        let (over, under) = (was + d, was - d);
        let fits = |p: f32| has(tones, class(p));
        // (Not the note just sung again, where it moved.)
        let (a, b) = if up { (over, under) } else { (under, over) };
        let still = |p: f32| p == from && last.is_some_and(|l| l.0 != was);
        match (fits(a), fits(b)) {
            (true, true) if still(a) => return b,
            (true, _) => return a,
            (_, true) => return b,
            _ => {}
        }
    }
    was
}
