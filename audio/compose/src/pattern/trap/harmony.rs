//! Harmony as pitch classes: a chord is a root and a set of the twelve
//! classes, so a minor ninth, a Lydian `maj7#11`, a Phrygian flat second
//! and a rootless voicing are all the same kind of thing. Notes are MIDI
//! numbers.

pub(super) const NATURAL_MINOR: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];
pub(super) const HARMONIC_MINOR: [i32; 7] = [0, 2, 3, 5, 7, 8, 11];
pub(super) const PHRYGIAN: [i32; 7] = [0, 1, 3, 5, 7, 8, 10];

fn bit(note: i32) -> u16 {
    1u16 << (note.rem_euclid(12) as u32)
}

/// A set of pitch classes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Pcs(u16);

impl Pcs {
    /// The classes `intervals` semitones over `root`.
    pub(super) fn of(root: i32, intervals: &[i32]) -> Pcs {
        Pcs(intervals.iter().fold(0, |set, i| set | bit(root + i)))
    }

    pub(super) fn mask(self) -> u16 {
        self.0
    }

    /// Whether the note `midi` is of one of its classes.
    pub(super) fn has(self, midi: i32) -> bool {
        self.0 & bit(midi) != 0
    }

    pub(super) fn union(self, other: Pcs) -> Pcs {
        Pcs(self.0 | other.0)
    }

    fn without(self, note: i32) -> Pcs {
        Pcs(self.0 & !bit(note))
    }

    /// Its note nearest `midi` within `floor..=ceil` (the lower of two as
    /// near); `midi` held in that range if it has none there.
    pub(super) fn nearest(self, midi: i32, floor: i32, ceil: i32) -> i32 {
        let (floor, ceil) = (floor.min(ceil), floor.max(ceil));
        let held = midi.clamp(floor, ceil);
        (floor..=ceil)
            .filter(|n| self.has(*n))
            .min_by_key(|n| ((n - held).abs(), *n))
            .unwrap_or(held)
    }
}

/// A chord: its root (a pitch class, which the 808 plays) and its tones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Chord {
    pub root: i32,
    pub tones: Pcs,
}

impl Chord {
    pub(super) fn of(root: i32, intervals: &[i32]) -> Chord {
        Chord {
            root: root.rem_euclid(12),
            tones: Pcs::of(root, intervals),
        }
    }

    /// `count` of its tones upward from the first root at or over `floor`,
    /// the root itself left out: the root is the 808's.
    pub(super) fn rootless(&self, floor: i32, count: usize) -> Vec<i32> {
        let from = floor + (self.root - floor).rem_euclid(12);
        let tones = self.tones.without(self.root);
        (from..=120).filter(|n| tones.has(*n)).take(count).collect()
    }
}
