//! What a section stands on: the chords sounding under it, bar by bar.
//!
//! A note does not know its chord while it is written: it may yet be turned
//! round, mirrored, delayed or slowed. So its pitch is settled last, when
//! what plays it is given it and the moment it sounds is known. Whatever
//! was done to a tune on the way, it is on the chord it is heard with.

use super::music::{Event, Music, Pull, What};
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

    /// The pitch class of its note `k` (1 its root, 3 its third); its root
    /// where it has none.
    fn note(self, k: i64) -> i32 {
        let up: &[i32] = match k {
            3 => &[3, 4, 2, 5],
            5 => &[7, 6, 8],
            7 => &[10, 11, 9],
            _ => &[0],
        };
        let up = up.iter().find(|u| self.has_class(self.root + **u));
        (self.root + up.copied().unwrap_or(0)).rem_euclid(12)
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

/// The most notes a section's chords are written in.
const MOST: usize = 8192;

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
    pub fn of(m: &Music, from: Q, key: i32, mode: Scale) -> Result<Ground, Refused> {
        let key = mode.pitch_classes(key);
        let mut notes: Vec<(Q, Q, f32)> = Vec::new();
        for e in &m.events {
            if let What::Note { pitch, .. } = e.what {
                notes.push((e.at, e.at.plus(e.len)?, pitch));
            }
        }
        if notes.len() > MOST {
            return Err(Refused(format!("chords of more than {MOST} notes")));
        }
        notes.sort_by_key(|n| n.0);
        let mut chords: Vec<Chord> = Vec::new();
        let mut sounding: Vec<(Q, f32)> = Vec::new();
        for now in notes.chunk_by(|a, b| a.0 == b.0) {
            let Some(at) = now.first().map(|n| n.0) else {
                continue;
            };
            sounding.retain(|s| s.0 > at);
            sounding.extend(now.iter().map(|n| (n.1, n.2)));
            let low = sounding.iter().map(|s| s.1).min_by(f32::total_cmp);
            let Some(root) = low.map(class) else {
                continue;
            };
            let mut tones = sounding.iter().fold(0u16, |t, s| t | 1 << class(s.1));
            if tones.count_ones() < 3 {
                let third = [3, 4].into_iter().find(|t| has(key, root + t));
                tones |= 1 << (root + third.unwrap_or(3)).rem_euclid(12);
            }
            chords.push(Chord { at, tones, root });
        }
        Ok(Ground { from, chords, key })
    }

    /// The chord at bar `t` of the song.
    pub fn at(&self, t: Q) -> Option<Chord> {
        let t = t.minus(self.from).ok()?;
        let past = self.chords.partition_point(|c| c.at <= t);
        self.chords.get(past.saturating_sub(1)).copied()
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

    /// What of `m` is nobody's yet, begun at bar `now` of the song, on these
    /// chords: what leans goes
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
            if e.part.is_some() || e.pull == Pull::Free {
                continue;
            }
            let pull = e.pull;
            let at = now.plus(e.at)?;
            let leans = Ground::leans(at, e);
            let (What::Note { pitch, .. }, Some(chord)) = (&mut e.what, self.at(at)) else {
                continue;
            };
            let was = *pitch;
            let told = match pull {
                Pull::Of(k) => Some(1 << chord.note(k)),
                Pull::In => Some(chord.tones),
                _ => None,
            };
            if let Some(tones) = told {
                *pitch = nearest(was, tones, None);
                last = Some((was, *pitch));
                continue;
            }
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
pub(super) fn nearest(was: f32, tones: u16, last: Option<(f32, f32)>) -> f32 {
    let up = last.is_none_or(|(before, _)| was >= before);
    let from = last.map_or(was, |l| l.1);
    // (It may be there already; and there is no note under 0 or over 127.)
    if has(tones, class(was)) {
        return was;
    }
    for d in 1..=11 {
        let d = d as f32;
        let (over, under) = (was + d, was - d);
        let fits = |p: f32| (0.0..=127.0).contains(&p) && has(tones, class(p));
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
