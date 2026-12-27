//! Songs that say a thing twice do not all go on from it the same way, whatever
//! their genre. Heard in the strokes that survived, not in what a phrase is called.

use crate::vau::{self, Beat, Sound};
use std::collections::BTreeMap;

/// When (a bar is 96 ticks: sixteenths, triplets and short rolls) and how high.
type Line = Vec<(i32, i32)>;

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

/// One vote per song: the answer to the first non-flat four-note cell
/// stated twice. Decide which cell to use *before* looking at the answer.
/// The ground can pull a note a minor third to its nearest chord tone.
fn answer(line: &[(i32, i32)], tolerance: i32) -> Option<Vec<i32>> {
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
fn turns(mut directions: Vec<i32>) -> Vec<i32> {
    directions.retain(|&d| d != 0);
    directions.dedup();
    directions
}

/// The tune of a song: the highest voice that sings and is no broken chord.
fn tune(beats: &[Beat]) -> Line {
    let mut parts: BTreeMap<&str, Line> = BTreeMap::new();
    for beat in beats {
        if let Sound::Note(p) = beat.what {
            let at = (beat.at * 96.0).round() as i32;
            let line = parts.entry(&beat.who).or_default();
            line.push((at, p.round() as i32));
        }
    }
    for line in parts.values_mut() {
        line.sort_unstable();
        line.dedup();
    }
    (parts.into_values())
        .filter(|l| sings(l) && !broken_chords(l))
        .max_by_key(|l| (mean(l), l.clone()))
        .unwrap_or_default()
}

#[test]
fn a_tune_is_heard_under_a_broken_chord_and_its_answer_in_any_key() {
    let said = [0, 2, -2, 1, 0, 2, -2, 1, 0, 2, 4, 6, 4, 2, 0, -2];
    let heard = |key: i32| {
        let mut beats = Vec::new();
        for (i, p) in said.iter().enumerate() {
            let chord = [72, 76, 79, 84][i % 4];
            for (who, p) in [("high", chord), ("lead", key + p)] {
                beats.push(Beat {
                    at: i as f64 / 8.,
                    who: who.into(),
                    what: Sound::Note(p as f32),
                });
            }
        }
        tune(&beats)
    };
    let pitches: Vec<i32> = heard(60).iter().map(|n| n.1 - 60).collect();
    assert_eq!(pitches, said);
    for key in [55, 60] {
        assert_eq!(answer(&heard(key), 0).unwrap(), [1, 1, 1, -1, -1, -1, -1]);
        assert_eq!(turns(answer(&heard(key), 3).unwrap()), [1, -1]);
    }
}

// Conditional null: within each answer, keep its number of rises, falls
// and flat steps, but give every ordering equal weight. Flat steps have
// no effect on turns, so count just the ways to place the rises among
// the moving steps. E.g. +++---- has one chance in 35 of a single peak.
fn shuffled(directions: &[i32]) -> BTreeMap<Vec<i32>, f64> {
    let n = directions.iter().filter(|&&d| d != 0).count();
    let up = directions.iter().filter(|&&d| d > 0).count();
    let mut counts = BTreeMap::new();
    let mut total = 0.;
    for mask in 0..(1u32 << n) {
        if mask.count_ones() as usize == up {
            let shape = turns(
                (0..n)
                    .map(|i| if mask & (1 << i) == 0 { -1 } else { 1 })
                    .collect(),
            );
            *counts.entry(shape).or_default() += 1.;
            total += 1.;
        }
    }
    for count in counts.values_mut() {
        *count /= total;
    }
    counts
}

// Probability that at least k independent songs give this answer. Each
// song has its own chance p; never count the repetitions within a song.
fn at_least(k: usize, chances: impl Iterator<Item = f64>) -> f64 {
    let mut mass = vec![1.];
    for p in chances {
        mass.push(0.);
        for i in (1..mass.len()).rev() {
            mass[i] = mass[i] * (1. - p) + mass[i - 1] * p;
        }
        mass[0] *= 1. - p;
    }
    mass.into_iter().skip(k).sum()
}

#[test]
fn chances_count_orderings_not_songs_or_sections() {
    let chances = shuffled(&[1, 1, 1, -1, -1, -1, -1]);
    assert_eq!(chances[&[1, -1][..]], 1. / 35.);
    assert_eq!(at_least(2, [0.25, 0.5, 1.].into_iter()), 0.625);
}

#[test]
fn different_genres_do_not_all_answer_a_repeated_cell_the_same_way() {
    // At most fourteen nonempty shapes (two directions to start in,
    // one to seven runs). Bonferroni over every shape and genre before
    // even asking that the same excess occur in two different genres.
    let threshold = 0.05 / (14 * vau::GENRES.len()) as f64;
    let mut excess = BTreeMap::<_, Vec<_>>::new();
    for genre in vau::GENRES {
        let mut songs = BTreeMap::<_, Vec<_>>::new();
        let mut draws = Vec::new();
        for number in 61500..61564 {
            // (Its notes and no more: nobody has to be ready to sound them.)
            let page = vau::page(genre, number).unwrap();
            let song = vau::song("page", &page, vau::shelf).unwrap();
            if let Some(reply) = answer(&tune(&vau::sounds(&song).unwrap()), 3) {
                draws.push(shuffled(&reply));
                songs.entry(turns(reply)).or_default().push(number);
            }
        }
        // (Heard in 55 to 62 of the 64, in living in 38: with none it would hold
        // of anything.)
        let least = if genre == "living" { 34 } else { 50 };
        assert!(draws.len() >= least, "{genre}: {} answers", draws.len());
        for (shape, ids) in songs {
            let p = at_least(
                ids.len(),
                draws
                    .iter()
                    .map(|draw| draw.get(&shape).copied().unwrap_or(0.)),
            );
            if p < threshold {
                excess.entry(shape).or_default().push((genre, p, ids));
            }
        }
    }
    excess.retain(|_, genres| genres.len() >= 2);
    assert!(
        excess.is_empty(),
        "same turns after a repeated cell (genre, chance, songs): {excess:?}"
    );
}
