//! Chords that move one voice at a time, round a loop that closes.
//!
//! - Every change of chord is one of the involutions `P`, `L`, `R` on three
//!   sounding pitches: two stay as they are, one moves a semitone or two.
//! - A song's loop is one of all the walks of 4, 6 or 8 such changes that
//!   come home with every voice where it began, over eight bars.
//! - Its bass stays on its note while the chord above still holds it, so
//!   inversions come of themselves.
//! - A melody through `attune` keeps its rhythm and contour: strong notes go
//!   to the chord (two semitones at most), passing ones to its nearest mode.

use crate::pattern::tower::Scale;

/// One of the three Neo-Riemannian parsimonious involutions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    P,
    L,
    R,
}

impl Op {
    pub const ALL: [Op; 3] = [Op::P, Op::L, Op::R];

    const fn index(self) -> usize {
        match self {
            Op::P => 0,
            Op::L => 1,
            Op::R => 2,
        }
    }
}

/// A consonant triad voiced in concrete semitones relative to tonic (`0` at
/// `world.octave`): `[root, third, fifth]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Triad {
    pub pitches: [i32; 3],
    pub major: bool,
}

impl Triad {
    pub const fn home(major: bool) -> Self {
        Self {
            pitches: if major { [0, 4, 7] } else { [0, 3, 7] },
            major,
        }
    }

    pub const fn root_pc(self) -> u8 {
        self.pitches[0].rem_euclid(12) as u8
    }

    pub const fn vertex(self) -> usize {
        (self.root_pc() as usize) * 2 + if self.major { 1 } else { 0 }
    }

    /// Pitch-class bitmask of the triad's three notes.
    pub const fn mask(self) -> u16 {
        let [a, b, c] = self.pitches;
        (1u16 << a.rem_euclid(12)) | (1u16 << b.rem_euclid(12)) | (1u16 << c.rem_euclid(12))
    }

    pub const fn contains_pc(self, pc: i32) -> bool {
        (self.mask() & (1u16 << pc.rem_euclid(12))) != 0
    }

    /// Exact pitch-space involution: two voices remain identical, one shifts
    /// by 1 (`P`, `L`) or 2 (`R`) semitones.
    pub const fn apply(self, op: Op) -> Self {
        let [r, t, f] = self.pitches;
        if self.major {
            match op {
                Op::P => Self {
                    pitches: [r, t - 1, f],
                    major: false,
                },
                Op::L => Self {
                    pitches: [t, f, r - 1],
                    major: false,
                },
                Op::R => Self {
                    pitches: [f + 2, r, t],
                    major: false,
                },
            }
        } else {
            match op {
                Op::P => Self {
                    pitches: [r, t + 1, f],
                    major: true,
                },
                Op::L => Self {
                    pitches: [f + 1, r, t],
                    major: true,
                },
                Op::R => Self {
                    pitches: [t, f, r - 2],
                    major: true,
                },
            }
        }
    }

    /// Sorted voiced pitches, lowest first.
    pub const fn sorted(self) -> [i32; 3] {
        let [mut a, mut b, mut c] = self.pitches;
        if a > b {
            (a, b) = (b, a);
        }
        if b > c {
            (b, c) = (c, b);
        }
        if a > b {
            (a, b) = (b, a);
        }
        [a, b, c]
    }
}

/// The harmonic state at one bar of the song.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BarState {
    pub triad: Triad,
    /// Inertial bass pitch in semitones relative to tonic (`-5..=6`).
    pub bass: i32,
    /// Whether the bass attacks anew on this bar (`false` = sustained pedal hold).
    pub bass_attack: bool,
}

/// Which loop: of so many changes (4, 6 or 8), never further from home than
/// `reach` of them, the `which`th there is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Params {
    pub changes: usize,
    pub reach: u8,
    pub which: usize,
    /// Whether home is major.
    pub major: bool,
}

/// The triad at a vertex moved by `op`.
fn vertex_step(v: usize, op: Op) -> usize {
    let mut t = Triad::home(v % 2 == 1);
    t.pitches = t.pitches.map(|p| p + (v / 2) as i32);
    t.apply(op).vertex()
}

/// Undirected Tonnetz distance from `home` for all 24 vertices.
fn distances(home: usize) -> [u8; 24] {
    let mut dist = [u8::MAX; 24];
    let mut queue = [0usize; 24];
    let (mut head, mut tail) = (0usize, 0usize);
    if let Some(d) = dist.get_mut(home) {
        *d = 0;
    }
    if let Some(q) = queue.get_mut(tail) {
        *q = home;
        tail += 1;
    }
    while head < tail {
        let Some(&u) = queue.get(head) else {
            break;
        };
        head += 1;
        let du = dist.get(u).copied().unwrap_or(u8::MAX);
        for op in Op::ALL {
            let v = vertex_step(u, op);
            if dist.get(v).copied() == Some(u8::MAX) {
                if let Some(d) = dist.get_mut(v) {
                    *d = du.saturating_add(1);
                }
                if let Some(q) = queue.get_mut(tail) {
                    *q = v;
                    tail += 1;
                }
            }
        }
    }
    dist
}

/// Fold a pitch class `0..12` into the bass register `-5..=6` (nearest to `prev`
/// when possible while staying strictly inside `-5..=6`).
const fn bass_register(pc: u8) -> i32 {
    let r = (pc % 12) as i32;
    if r > 6 { r - 12 } else { r }
}

/// Every loop of `changes` changes within `reach`: home once, three chords
/// at least, a change taken straight back twice at most, and every voice
/// back where it was.
pub fn loops(changes: usize, reach: u8, major: bool) -> Vec<Vec<Op>> {
    let home = Triad::home(major);
    let away = distances(home.vertex());
    let mut out = Vec::new();
    let mut open = vec![(home, Vec::new())];
    while let Some((at, word)) = open.pop() {
        for op in Op::ALL {
            let next = at.apply(op);
            let mut word: Vec<Op> = word.clone();
            word.push(op);
            let far = away.get(next.vertex()).copied().unwrap_or(u8::MAX);
            if word.len() == changes {
                if next.sorted() == home.sorted() && !dull(home, &word) {
                    out.push(word);
                }
            } else if (1..=reach).contains(&far) {
                open.push((next, word));
            }
        }
    }
    out
}

fn dull(home: Triad, word: &[Op]) -> bool {
    let back = (word.iter().zip(word.iter().cycle().skip(1))).filter(|(a, b)| a == b);
    let mut at = home;
    let mut seen = std::collections::BTreeSet::new();
    for op in word {
        seen.insert(at.vertex());
        at = at.apply(*op);
    }
    back.count() > 2 || seen.len() < 3
}

/// The song's loop, bar by bar: always eight.
pub fn cycle(p: Params) -> Vec<BarState> {
    let changes = (p.changes / 2 * 2).clamp(4, 8);
    let home = Triad::home(p.major);
    let all = loops(changes, p.reach.clamp(2, 4), p.major);
    let word = (all.get(p.which % all.len().max(1)).cloned()).unwrap_or_default();
    // The chords, home first, and how long each: home and the middle hold
    // where there is time.
    let mut chords = vec![home];
    for op in word.iter().take(word.len().saturating_sub(1)) {
        let last = chords.last().copied().unwrap_or(home);
        chords.push(last.apply(*op));
    }
    let n = chords.len();
    let mut out: Vec<BarState> = Vec::new();
    for (k, triad) in chords.into_iter().enumerate() {
        let bars = match n {
            8 => 1,
            6 => 1 + usize::from(k == 0 || k == 3),
            _ => 8 / n,
        };
        for _ in 0..bars {
            let held = (out.last())
                .filter(|b| triad.contains_pc(b.bass))
                .map(|b| b.bass);
            out.push(BarState {
                triad,
                bass: held.unwrap_or_else(|| bass_register(triad.root_pc())),
                bass_attack: held.is_none(),
            });
        }
    }
    out
}

/// So many bars of it from its first, round and round.
pub fn bars(p: Params, n: usize) -> Vec<BarState> {
    cycle(p)
        .into_iter()
        .cycle()
        .take(n)
        .enumerate()
        .map(|(k, b)| BarState {
            bass_attack: b.bass_attack || k % 8 == 0,
            ..b
        })
        .collect()
}

/// Bitmask of the local 7-note modal scale built around `triad`, preserving
/// as many tones as possible from the song's home scale (`home_mask`, rotated
/// relative to tonic = 0).
pub fn local_scale_mask(triad: Triad, home_scale: Scale) -> u16 {
    let home_mask = home_scale.pitch_classes(0);
    let r = i32::from(triad.root_pc());
    let has = |offset: i32| (home_mask & (1u16 << (r + offset).rem_euclid(12))) != 0;
    let offsets: [i32; 7] = if triad.major {
        let fourth = if has(6) && !has(5) { 6 } else { 5 };
        let seventh = if has(10) && !has(11) { 10 } else { 11 };
        [0, 2, 4, fourth, 7, 9, seventh]
    } else {
        let second = if has(1) && !has(2) { 1 } else { 2 };
        let sixth = if has(9) && !has(8) { 9 } else { 8 };
        let seventh = if has(11) && !has(10) { 11 } else { 10 };
        [0, second, 3, 5, 7, sixth, seventh]
    };
    let mut mask = 0u16;
    for off in offsets {
        mask |= 1u16 << (r + off).rem_euclid(12);
    }
    mask
}

/// Project a MIDI pitch `raw` onto the nearest pitch in `target_mask` (pitch
/// classes relative to `home_key`), breaking ties to preserve melodic contour
/// relative to `(prev_raw, prev_out)`.
pub fn attune_pitch(
    raw: f32,
    triad: Triad,
    home_key: i32,
    home_scale: Scale,
    strong: bool,
    prev: Option<(f32, f32)>,
) -> f32 {
    let mask = if strong {
        triad.mask()
    } else {
        local_scale_mask(triad, home_scale)
    };
    let base = raw.round() as i32;
    let frac = raw - base as f32;
    let in_mask = |midi: i32| {
        let rel = (midi - home_key).rem_euclid(12);
        (mask & (1u16 << rel)) != 0
    };
    if in_mask(base) {
        return raw;
    }
    let desired_dir = prev.map(|(pr, po)| {
        let raw_dir = (raw - pr).total_cmp(&0.0);
        (raw_dir, po.round() as i32)
    });
    for d in 1..=6i32 {
        let (lo, hi) = (base - d, base + d);
        match (in_mask(lo), in_mask(hi)) {
            (true, false) => return lo as f32 + frac,
            (false, true) => return hi as f32 + frac,
            (true, true) => {
                if let Some((raw_dir, prev_midi)) = desired_dir {
                    use std::cmp::Ordering;
                    let pick = match raw_dir {
                        Ordering::Greater if hi != prev_midi => hi,
                        Ordering::Less if lo != prev_midi => lo,
                        Ordering::Greater => lo,
                        Ordering::Less => hi,
                        Ordering::Equal => {
                            if (lo - prev_midi).abs() <= (hi - prev_midi).abs() {
                                lo
                            } else {
                                hi
                            }
                        }
                    };
                    return pick as f32 + frac;
                }
                return lo as f32 + frac;
            }
            (false, false) => {}
        }
    }
    raw
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_loop_moves_one_voice_at_a_time_and_closes() {
        for (changes, reach, major) in [(4, 2, false), (6, 3, false), (8, 3, true), (8, 4, false)] {
            let all = loops(changes, reach, major);
            assert!(all.len() >= 4, "{changes} {reach}: {}", all.len());
            let home = Triad::home(major);
            for word in &all {
                let mut at = home;
                for op in word {
                    let next = at.apply(*op);
                    let kept = next.pitches.iter().filter(|p| at.pitches.contains(p));
                    assert_eq!(kept.count(), 2);
                    assert_eq!(next.apply(*op).sorted(), at.sorted());
                    assert_ne!(next.major, at.major);
                    at = next;
                }
                assert_eq!(at.sorted(), home.sorted(), "{word:?}");
            }
        }
    }

    #[test]
    fn a_loop_is_eight_bars_from_home_and_its_bass_is_always_in_the_chord() {
        for changes in [4, 6, 8] {
            for which in 0..200 {
                let p = Params {
                    changes,
                    reach: 3,
                    which,
                    major: false,
                };
                let all = cycle(p);
                assert_eq!(all.len(), 8);
                assert_eq!(all[0].triad, Triad::home(false));
                assert!(all.iter().all(|b| b.triad.contains_pc(b.bass)));
                let mut roots: Vec<u8> = all.iter().map(|b| b.triad.root_pc()).collect();
                // The same again eight bars on, and not one chord held.
                let twice: Vec<u8> = bars(p, 16).iter().map(|b| b.triad.root_pc()).collect();
                assert_eq!(twice[..8], twice[8..]);
                roots.sort_unstable();
                roots.dedup();
                assert!(roots.len() >= 2, "{p:?}");
            }
        }
    }
}
