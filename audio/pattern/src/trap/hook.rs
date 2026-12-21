//! The hook: a motif of a bar or two with rests in it, said four times
//! as `A A A' B` (only its tail changes), the rests it leaves
//! ([`breaths`]), and its half-time shadow ([`shadow`]).

use super::harmony::{Chord, Pcs};
use seed::Rng;

/// Ticks in a beat, in a bar of four and in a sixteenth.
pub(super) const BEAT: u32 = 240;
pub(super) const BAR: u32 = 4 * BEAT;
pub(super) const STEP: u32 = BEAT / 4;

/// No melody, pad or shadow note is written under this MIDI note (G3,
/// 196 Hz): what is under it is the 808's.
pub(super) const FLOOR: i32 = 55;
/// The highest note a hook is written on.
pub(super) const CEIL: i32 = 96;
/// The least share of a motif's cell that is rest.
const BREATH: f32 = 0.42;

/// What a note of the motif is, before it meets a chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pitch {
    /// The semitone over home: the flat sixth, or the Phrygian second.
    /// The same note in every bar, whatever the chord.
    Lean,
    /// Where the lean falls: the fifth, or the tonic.
    Home,
    /// The chord's tone nearest so many semitones from home.
    Tone(i32),
    /// The same of the scale and the chord together: a passing note.
    Pass(i32),
}

/// A note of the motif: ticks from its cell's start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Cell {
    pub at: u32,
    pub len: u32,
    pub pitch: Pitch,
    pub loud: f32,
}

/// A note of a hook, an answer, a chord or the shadow: ticks from the
/// song's start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct HookNote {
    pub at: u32,
    pub len: u32,
    pub midi: i32,
    pub loud: f32,
}

/// The motif: a head every cell begins with, and the three tails a cell
/// may end on.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Motif {
    pub cell_ticks: u32,
    pub head: Vec<Cell>,
    /// The tails of `A`, `A'` and `B`.
    pub tails: [Vec<Cell>; 3],
}

/// What a hook is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shape {
    /// A semitone lean on the downbeat that falls home, then a leap.
    Lean,
    /// The chord broken upward or downward in eighths.
    Arp,
    /// Two high notes a bar, far apart, left to ring in the room.
    Bell,
    /// Long notes, sung.
    Chant,
}

/// The tail each of a phrase's four cells ends on: `A A A' B`.
pub(super) const PHRASE: [usize; 4] = [0, 0, 1, 2];

/// Rhythms, in sixteenths from the cell's start: (onset, length).
type Rhythm = &'static [(u32, u32)];

const HEADS: [Rhythm; 5] = [
    &[(0, 2), (3, 2), (6, 3)],
    &[(0, 3), (4, 1), (6, 3)],
    &[(0, 2), (2, 2), (6, 2)],
    &[(0, 3), (6, 2), (8, 2)],
    &[(0, 1), (3, 2), (6, 3)],
];
/// The heads of a broken chord, of bells and of a chant, and the
/// semitones from home each of their notes is nearest.
const ARP_HEADS: [Rhythm; 4] = [
    &[(0, 2), (2, 2), (4, 2), (6, 2)],
    &[(0, 3), (3, 3), (6, 2), (8, 2)],
    &[(0, 2), (3, 2), (6, 2), (9, 2)],
    &[(0, 2), (2, 2), (4, 2), (7, 2)],
];
const ARP_LINES: [[i32; 4]; 5] = [
    [0, 3, 7, 12],
    [12, 7, 3, 0],
    [0, 7, 3, 7],
    [-5, 0, 3, 7],
    [7, 12, 7, 3],
];
const BELL_HEADS: [Rhythm; 4] = [
    &[(0, 2), (6, 2)],
    &[(0, 3), (4, 2)],
    &[(2, 2), (8, 2)],
    &[(0, 2), (3, 2), (6, 2)],
];
const BELL_LINES: [[i32; 4]; 4] = [[12, 7, 12, 0], [7, 12, 3, 0], [0, 12, 7, 0], [12, 8, 7, 0]];
const CHANT_HEADS: [Rhythm; 4] = [&[(0, 6), (8, 4)], &[(0, 4), (6, 6)], &[(0, 8)], &[(0, 5), (6, 3)]];
const CHANT_LINES: [[i32; 4]; 4] = [[0, -2, 0, 0], [3, 0, 0, 0], [7, 3, 0, 0], [0, 5, 0, 0]];

/// A one-bar cell's tails and answers.
const TAILS: [Rhythm; 4] = [
    &[(12, 2)],
    &[(11, 1), (12, 2)],
    &[(10, 2)],
    &[(12, 1), (14, 1)],
];
const ANSWERS: [Rhythm; 3] = [
    &[(10, 1), (12, 3)],
    &[(10, 2), (13, 2)],
    &[(11, 1), (12, 1), (14, 2)],
];
/// A two-bar cell's: its second bar.
const LONG_TAILS: [Rhythm; 3] = [&[(16, 4)], &[(16, 3), (22, 2)], &[(18, 2), (20, 4)]];
const LONG_ANSWERS: [Rhythm; 2] = [&[(16, 2), (19, 2), (22, 4)], &[(16, 3), (20, 4)]];

fn picked<T: Copy>(rng: &mut Rng, of: &[T], or: T) -> T {
    rng.pick(of).copied().unwrap_or(or)
}

fn cell((at, len): (u32, u32), pitch: Pitch, loud: f32) -> Cell {
    Cell {
        at: at * STEP,
        len: len * STEP,
        pitch,
        loud,
    }
}

impl Motif {
    /// A motif of `shape`, of `bars` bars (one or two) a cell.
    pub(super) fn write(rng: &mut Rng, bars: u32, shape: Shape) -> Motif {
        let long = bars >= 2;
        let cell_ticks = BAR * if long { 2 } else { 1 };
        let tails: &[Rhythm] = if long { &LONG_TAILS } else { &TAILS };
        let answers: &[Rhythm] = if long { &LONG_ANSWERS } else { &ANSWERS };
        let tail = picked(rng, tails, &[]);
        let answer = picked(rng, answers, &[]);
        let toned = |line: [i32; 4]| line.map(Pitch::Tone);
        let (rhythm, pitches) = match shape {
            // The lean on the downbeat, accented, falls home; then a leap
            // to a tone of the chord.
            Shape::Lean => {
                let leap = picked(rng, &[-5, -4, -2, 3, 4, 5, 7], 3);
                (
                    picked(rng, &HEADS, &[(0, 2)]),
                    [Pitch::Lean, Pitch::Home, Pitch::Tone(leap), Pitch::Home],
                )
            }
            Shape::Arp => (
                picked(rng, &ARP_HEADS, &[(0, 2)]),
                toned(picked(rng, &ARP_LINES, [0, 3, 7, 12])),
            ),
            Shape::Bell => (
                picked(rng, &BELL_HEADS, &[(0, 2)]),
                toned(picked(rng, &BELL_LINES, [12, 7, 12, 0])),
            ),
            Shape::Chant => {
                let line = picked(rng, &CHANT_LINES, [0, -2, 0, 0]);
                let [first, second, ..] = toned(line);
                (
                    picked(rng, &CHANT_HEADS, &[(0, 8)]),
                    [first, second, Pitch::Home, Pitch::Home],
                )
            }
        };
        let louds = [0.95, 0.7, 0.8, 0.72];
        let head: Vec<Cell> = (rhythm.iter().zip(pitches).zip(louds))
            .map(|((r, pitch), loud)| cell(*r, pitch, loud))
            .collect();
        // `A` ends low, `A'` the same but lifted, as a question.
        let low = picked(rng, &[-7, -5, -3, 0, 2], -3);
        let lift = picked(rng, &[3, 4, 5], 4);
        let ending = |last: i32| -> Vec<Cell> {
            let n = tail.len();
            let note = |(i, r): (usize, &(u32, u32))| {
                if i + 1 == n {
                    cell(*r, Pitch::Tone(last), 0.78)
                } else {
                    cell(*r, Pitch::Pass(last + 2), 0.6)
                }
            };
            tail.iter().enumerate().map(note).collect()
        };
        let (mut a, mut lifted) = (ending(low), ending(low + lift));
        // A ghost pickup into the next cell's lean, where there is room.
        let last = cell_ticks / STEP - 1;
        let free = tail.iter().all(|(at, len)| at + len <= last);
        if free && head.len() + tail.len() < 6 && rng.chance(0.6) {
            let ghost = cell((last, 1), Pitch::Home, 0.32);
            a.push(ghost);
            lifted.push(ghost);
        }
        // `B` answers: down by step onto a tone near home, held.
        let n = answer.len();
        let fall = |(i, r): (usize, &(u32, u32))| {
            let over = 2 * (n - 1 - i) as i32;
            let pitch = if over == 0 {
                Pitch::Tone(0)
            } else {
                Pitch::Pass(over + 1)
            };
            cell(*r, pitch, if over == 0 { 0.85 } else { 0.66 })
        };
        let b = answer.iter().enumerate().map(fall).collect();
        let mut motif = Motif {
            cell_ticks,
            head,
            tails: [a, lifted, b],
        };
        motif.breathe();
        motif
    }

    /// The notes of a cell ending on tail `tail`.
    fn cell(&self, tail: usize) -> impl Iterator<Item = &Cell> {
        let none: &[Cell] = &[];
        let tail = self.tails.get(tail).map_or(none, Vec::as_slice);
        self.head.iter().chain(tail)
    }

    /// The share of a cell ending on `tail` that is rest, 0..1.
    pub(super) fn rest_share(&self, tail: usize) -> f32 {
        let sounded: u32 = self.cell(tail).map(|c| c.len).sum();
        1.0 - sounded as f32 / self.cell_ticks.max(1) as f32
    }

    /// Shortens its longest notes, a sixteenth at a time, until every
    /// cell is at least [`BREATH`] rest.
    fn breathe(&mut self) {
        for tail in 0..self.tails.len() {
            while self.rest_share(tail) < BREATH {
                let own = self.tails.get_mut(tail).into_iter().flatten();
                let longest = self.head.iter_mut().chain(own).max_by_key(|c| c.len);
                match longest {
                    Some(cell) if cell.len > STEP => cell.len -= STEP,
                    _ => break,
                }
            }
        }
    }
}

/// What a motif's pitches are measured from.
#[derive(Clone, Copy, Debug)]
pub(super) struct Tuning<'a> {
    /// The chord of every bar of the song.
    pub harmony: &'a [Chord],
    pub scale: Pcs,
    /// The MIDI note the lean falls to.
    pub home: i32,
    /// The lowest and highest note the hook is written on.
    pub span: (i32, i32),
}

/// The chord sounding at `tick`.
pub(super) fn chord_at(harmony: &[Chord], tick: u32) -> Chord {
    let bar = (tick / BAR) as usize;
    harmony
        .get(bar.min(harmony.len().saturating_sub(1)))
        .copied()
        .unwrap_or(Chord::of(0, &[0, 3, 7]))
}

/// A hook's home and span when its lean falls to the class `to`: the
/// octave of it nearest `centre` with a fourth of room under it over the
/// floor, and the notes around that an instrument of the hook plays.
pub(super) fn seat(to: i32, centre: i32) -> (i32, (i32, i32)) {
    let home = (FLOOR + 5..CEIL - 8)
        .filter(|n| (n - to).rem_euclid(12) == 0)
        .min_by_key(|n| ((n - centre).abs(), *n))
        .unwrap_or(centre);
    (home, ((home - 9).max(FLOOR), (home + 14).min(CEIL)))
}

impl Tuning<'_> {
    /// `pitch` at `tick`, over the chord sounding there.
    fn midi(&self, pitch: Pitch, tick: u32) -> i32 {
        let tones = chord_at(self.harmony, tick).tones;
        let (floor, ceil) = self.span;
        let from = |by: i32| (self.home + by).clamp(floor, ceil);
        match pitch {
            Pitch::Lean => from(1),
            Pitch::Home => from(0),
            Pitch::Tone(by) => tones.nearest(from(by), floor, ceil),
            Pitch::Pass(by) => tones.union(self.scale).nearest(from(by), floor, ceil),
        }
    }

    /// The cell of `motif` ending on `tail`, begun at `from` ticks and
    /// `heat` times as loud.
    fn sung(&self, motif: &Motif, tail: usize, from: u32, heat: f32) -> Vec<HookNote> {
        let note = |c: &Cell| HookNote {
            at: from + c.at,
            len: c.len,
            midi: self.midi(c.pitch, from + c.at),
            loud: (c.loud * heat).clamp(0.0, 1.0),
        };
        motif.cell(tail).map(note).collect()
    }

    /// The motif said over `bars` bars from `from` ticks: cell after
    /// cell, `A A A' B` and round again.
    pub(super) fn statement(&self, motif: &Motif, from: u32, bars: u32, heat: f32) -> Vec<HookNote> {
        let cells = bars * BAR / motif.cell_ticks.max(1);
        let cell = |k: u32| {
            let tail = PHRASE.get(k as usize % PHRASE.len()).copied().unwrap_or(0);
            self.sung(motif, tail, from + k * motif.cell_ticks, heat)
        };
        (0..cells).flat_map(cell).collect()
    }
}

/// The spans of `0..total` ticks in which no note of `notes` sounds: the
/// hook's rests, `(start, end)` with the end not in it, in order.
pub(super) fn breaths(notes: &[HookNote], total: u32) -> Vec<(u32, u32)> {
    let mut spans: Vec<(u32, u32)> = (notes.iter())
        .map(|n| (n.at, n.at.saturating_add(n.len)))
        .collect();
    spans.sort_unstable();
    let (mut rests, mut free) = (Vec::new(), 0);
    for (start, end) in spans {
        if start.min(total) > free {
            rests.push((free, start.min(total)));
        }
        free = free.max(end);
    }
    if free < total {
        rests.push((free, total));
    }
    rests
}

/// The half-time shadow of `lead` (a hook as said from `from` ticks):
/// each note twice as late after `from`, twice as long and an octave
/// down, then moved onto the nearest tone of the chord sounding where
/// it now falls, never under [`FLOOR`]. What would start at or after
/// `end` is left out; what would ring past it, or into the shadow's own
/// next note, is cut there.
pub(super) fn shadow(lead: &[HookNote], (from, end): (u32, u32), harmony: &[Chord]) -> Vec<HookNote> {
    let slowed = |n: &HookNote| {
        let at = from.saturating_add(n.at.saturating_sub(from).saturating_mul(2));
        let len = n.len.saturating_mul(2).min(end.saturating_sub(at));
        let tones = chord_at(harmony, at).tones;
        let midi = tones.nearest(n.midi - 12, FLOOR, FLOOR + 29);
        (at < end && len > 0).then_some(HookNote {
            at,
            len,
            midi,
            loud: (n.loud * 0.8).clamp(0.0, 1.0),
        })
    };
    let mut out: Vec<HookNote> = lead.iter().filter_map(slowed).collect();
    out.sort_by_key(|n| n.at);
    out.dedup_by_key(|n| n.at);
    let starts: Vec<u32> = out.iter().map(|n| n.at).collect();
    for (n, next) in out.iter_mut().zip(starts.iter().skip(1)) {
        n.len = n.len.min(next - n.at);
    }
    out
}
