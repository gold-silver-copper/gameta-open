//! Fingerprints from the strokes that survived, not from phrase definitions.

use super::vau::{Beat, Sound};
use std::collections::BTreeMap;

// A bar is 96 ticks (sixteenths, triplets and short rolls).
const BAR: i32 = 96;
type Line = Vec<(i32, i32)>;

/// Most frequent, first heard in a tie. Ties must not depend on the key.
fn mode<T: Ord>(items: impl Iterator<Item = T>) -> Option<T> {
    let mut counts = BTreeMap::new();
    for (i, item) in items.enumerate() {
        counts.entry(item).or_insert((0, std::cmp::Reverse(i))).0 += 1;
    }
    counts
        .into_iter()
        .max_by_key(|(_, weight)| *weight)
        .map(|(item, _)| item)
}

fn mean(line: &Line) -> i32 {
    100 * line.iter().map(|(_, p)| p).sum::<i32>() / line.len() as i32
}

fn sings(line: &Line) -> bool {
    // Exclude drones, two-note tolls and chord players. A single crossing
    // of two phrases on a downbeat shouldn't disqualify a whole voice.
    let chords = line.array_windows().filter(|[a, b]| a.0 == b.0).count();
    line.len() >= 8 && chords * 20 < line.len() && {
        let mut pitches = line.iter().map(|(_, p)| p).collect::<Vec<_>>();
        pitches.sort_unstable();
        pitches.dedup();
        pitches.len() >= 3
    }
}

// A chord may be broken rather than struck: repeated, evenly spaced
// stacks of thirds. Do not use the names of players to decide this.
fn broken_chords(line: &Line) -> bool {
    let stacks = line
        .array_windows()
        .filter(|[a, b, c]| {
            let x = b.1 - a.1;
            let y = c.1 - b.1;
            b.0 - a.0 == c.0 - b.0
                && x.signum() == y.signum()
                && (3..=5).contains(&x.abs())
                && (3..=5).contains(&y.abs())
        })
        .count();
    5 * stacks >= line.len()
}

fn steps(notes: &[(i32, i32)]) -> impl Iterator<Item = i32> + '_ {
    notes.array_windows().map(|[a, b]| (b.1 - a.1).signum())
}

fn gaps(notes: &[(i32, i32)]) -> impl Iterator<Item = i32> + '_ {
    notes.array_windows().map(|[a, b]| b.0 - a.0)
}

/// One vote per song: the answer to the first non-flat four-note cell
/// stated twice. Decide which cell to use *before* looking at the answer.
/// The ground can pull a note a minor third to its nearest chord tone.
pub fn answer(line: &[(i32, i32)], tolerance: i32) -> Option<Vec<i32>> {
    line.windows(16).find_map(|w| {
        let (cell, rest) = w.split_at(4);
        let (again, tail) = rest.split_at(4);
        (cell
            .iter()
            .zip(again)
            .all(|(a, b)| (a.1 - b.1).abs() <= tolerance)
            && steps(cell).any(|d| d != 0))
        .then(|| steps(tail).collect())
    })
}

/// A held pitch can turn a three-step climb into a two-step one. Ask
/// which way the phrase turns, not how long it keeps going that way.
pub fn turns(mut directions: Vec<i32>) -> Vec<i32> {
    directions.retain(|&d| d != 0);
    directions.dedup();
    directions
}

pub const NAMES: [&str; 10] = [
    "contour",
    "rhythm",
    "chords",
    "form",
    "drums",
    "bass",
    "named-contour",
    "named-rhythm",
    "sung-contour",
    "sung-rhythm",
];

pub struct Print {
    pub player: String,
    pub line: Line,
    pub patterns: [Vec<i32>; NAMES.len()],
}

// For each song use the most frequent complete 16-note phrase, independently
// for contour and timing. Slide a note at a time; do not assume a bar phase.
fn phrase(line: &[(i32, i32)], rhythm: bool) -> Vec<i32> {
    let size = line.len().clamp(2, 16);
    mode(
        line.windows(size)
            .filter(|w| !rhythm || gaps(w).all(|g| g <= 2 * BAR))
            .map(|w| {
                if rhythm {
                    gaps(w).collect()
                } else {
                    steps(w).collect()
                }
            }),
    )
    .unwrap_or_default()
}

// Mode of eight bars of bass notes of struck chords. The bottom voice
// is observable, the harmonic root isn't. Carry through held chords but
// not across long rests. Canonical rotation ignores the entry point.
fn harmony(line: &Line) -> Vec<i32> {
    let mut bottoms = BTreeMap::new();
    for &(at, pitch) in line {
        bottoms.entry(at / BAR).or_insert(pitch);
    }
    let Some((&start, _)) = bottoms.first_key_value() else {
        return vec![];
    };
    let end = bottoms.last_key_value().map_or(start, |(&at, _)| at);
    let bars: Vec<_> = (start..=end)
        .map(|i| {
            bottoms
                .range(..=i)
                .next_back()
                .and_then(|(&bar, &p)| (i - bar < 8).then_some(p))
        })
        .collect();
    mode(bars.windows(8).filter_map(|w| {
        let pitches = w.iter().copied().collect::<Option<Vec<_>>>()?;
        pitches
            .iter()
            .enumerate()
            .map(|(k, first)| {
                pitches
                    .iter()
                    .cycle()
                    .skip(k)
                    .take(8)
                    .map(|p| (p - first).rem_euclid(12))
                    .collect::<Vec<_>>()
            })
            .min()
    }))
    .unwrap_or_default()
}

fn low(line: &Line) -> Vec<i32> {
    let mut bars: BTreeMap<_, Vec<i32>> = BTreeMap::new();
    let mut root = 0;
    for &(at, p) in line {
        let bar = bars.entry(at / BAR).or_default();
        if bar.is_empty() {
            root = p;
        }
        bar.extend([at % BAR, p - root]);
    }
    mode(bars.into_values()).unwrap_or_default()
}

pub fn hear(beats: &[Beat]) -> Print {
    let mut parts: BTreeMap<&str, Line> = BTreeMap::new();
    let mut drums: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
    let mut bars = BTreeMap::new();
    for beat in beats {
        let at = (beat.at * f64::from(BAR)).round() as i32;
        let bar = at / BAR;
        let texture = bars.entry(bar).or_insert(0);
        let kind = match beat.what {
            Sound::Note(p) => {
                parts
                    .entry(&beat.who)
                    .or_default()
                    .push((at, p.round() as i32));
                continue;
            }
            Sound::Kick => 1,
            Sound::Snare => 2,
            Sound::Drum => 4,
        };
        *texture |= kind;
        drums.entry(bar).or_default().push(8 * (at % BAR) + kind);
    }
    for hits in drums.values_mut() {
        hits.sort_unstable();
    }
    for line in parts.values_mut() {
        line.sort_unstable();
        line.dedup();
        let mut last = None;
        for &(at, _) in line.iter() {
            let bar = at / BAR;
            if last != Some(bar) {
                *bars.entry(bar).or_default() += 8;
                last = Some(bar);
            }
        }
    }
    let voices = parts.iter().filter(|(_, l)| sings(l));
    let highest = voices.clone().max_by_key(|(_, l)| (mean(l), *l));
    let high = highest.map_or(&[][..], |(_, l)| l.as_slice());
    let lead = voices
        .filter(|(_, l)| !broken_chords(l))
        .max_by_key(|(_, l)| (mean(l), *l));
    // Book names are a separate control, never used in the distance or law.
    let named = [
        "lead", "hook", "voice", "line", "theme", "bow", "treble", "violins",
    ]
    .iter()
    .find_map(|&name| parts.get(name))
    .map_or(&[][..], Vec::as_slice);
    let bass = parts
        .values()
        .filter(|l| l.len() >= 8)
        .min_by_key(|l| mean(l));
    let chords = parts
        .values()
        .max_by_key(|l| l.array_windows().filter(|[a, b]| a.0 == b.0).count())
        .filter(|l| l.array_windows().any(|[a, b]| a.0 == b.0));
    // Approximate sections as changes of instrumentation lasting two or
    // more bars. Keep the order, not how long each section lasted.
    let mut form = Vec::new();
    let mut previous = None;
    for (bar, texture) in bars {
        if previous == Some((bar - 1, texture)) && form.last() != Some(&texture) {
            form.push(texture);
        }
        previous = Some((bar, texture));
    }
    let (player, line) =
        lead.map_or_else(Default::default, |(&name, l)| (name.to_owned(), l.clone()));
    let patterns = [
        phrase(high, false),
        phrase(high, true),
        chords.map_or_else(Vec::new, harmony),
        form,
        mode(drums.into_values()).unwrap_or_default(),
        bass.map_or_else(Vec::new, low),
        phrase(named, false),
        phrase(named, true),
        phrase(&line, false),
        phrase(&line, true),
    ];
    Print {
        player,
        line,
        patterns,
    }
}

// Histogram intersection (Sørensen similarity) of four-step fragments.
// Counts repeated fragments without requiring songs of the same length.
fn overlap(a: &[i32], b: &[i32]) -> f64 {
    let size = 4.min(a.len()).min(b.len());
    if size == 0 {
        return 0.;
    }
    let mut left = BTreeMap::new();
    for piece in a.windows(size) {
        *left.entry(piece).or_insert(0usize) += 1;
    }
    let mut common = 0;
    for piece in b.windows(size) {
        if let Some(n) = left.get_mut(piece)
            && *n > 0
        {
            *n -= 1;
            common += 1;
        }
    }
    2. * f64::from(common) / (a.len() + b.len() + 2 - 2 * size) as f64
}

/// Tune distance: compare every local contour, interval sequence and attack
/// pattern rather than only their modes. Relative gaps let the same tune
/// count at half time as well as at another tempo or another starting bar.
pub fn distance(a: &Print, b: &Print) -> Option<f64> {
    if a.line.is_empty() || b.line.is_empty() {
        return None;
    }
    let features = |l: &Line| -> [Vec<i32>; 3] {
        [
            steps(l).collect(),
            l.array_windows().map(|[a, b]| b.1 - a.1).collect(),
            l.array_windows()
                .map(|[a, b, c]| BAR * (b.0 - a.0) / (c.0 - a.0).max(1))
                .collect(),
        ]
    };
    let matches: f64 = features(&a.line)
        .iter()
        .zip(features(&b.line))
        .map(|(x, y)| overlap(x, &y))
        .sum();
    Some(1. - matches / 3.)
}
