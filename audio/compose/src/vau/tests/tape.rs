//! What a deck is told to play, whatever was done to the tape on the way.

use super::*;
use crate::pattern::score::{Edit, Part, Score, Tape};

/// One bar's band: a kit on tape at the song's own speed.
fn page(before: &str, bars: i64, body: &str) -> String {
    format!(
        "(phrase b (grid (kick \"X-------X-------\") (snare \"----X-------X---\") (hats \"x-x-x-x-x-x-x-x-\")))
{before}
(song t (bpm 120) (key d minor) (players (drums tight-kit (tape 120 0.2)) (sub 808-bass))
(section {bars} full {body}))"
    )
}

pub fn decks(s: &Score) -> Vec<&Tape> {
    (s.parts().iter())
        .filter_map(|p| match &p.1 {
            Part::Tape { tape, .. } => Some(&**tape),
            _ => None,
        })
        .collect()
}

/// Every play of a deck that sounds: when, how long, the slice it starts
/// on, and what is done to it.
pub fn plays(t: &Tape) -> Vec<(Q, Q, usize, Vec<Edit>)> {
    let mut out = Vec::new();
    for c in &t.phrases {
        let mut i = 0;
        while i < c.ground.len() {
            let own = c.plays.iter().find(|p| p.step as usize == i);
            let steps = own.map_or(1, |p| p.steps);
            let edits = own.map_or(Vec::new(), |p| p.edits.clone());
            if !edits.contains(&Edit::Rest) {
                out.push((
                    c.at.plus(c.step.times(i as i64).unwrap()).unwrap(),
                    c.step.times(i64::from(steps)).unwrap(),
                    c.ground[i],
                    edits,
                ));
            }
            i += steps as usize;
        }
    }
    out
}

fn deck(bars: i64, body: &str) -> Vec<(Q, Q, usize, Vec<Edit>)> {
    let (s, _) = score("t", &page("", bars, body), books).unwrap();
    decks(&s).first().map(|t| plays(t)).unwrap_or_default()
}

const BAR: &str = "abcdefghijklmnop";

#[test]
fn a_bar_of_tape_is_entered_in_its_middle() {
    let all = deck(1, &format!("(drums (skip 1/2 (chop b \"{BAR}|{BAR}\")))"));
    let first: Vec<_> = all.iter().take(8).map(|p| (p.0, p.2)).collect();
    let want: Vec<_> = (0..8).map(|i| (Q::sixteenths(i as i64), 8 + i)).collect();
    assert_eq!(first, want);
}

#[test]
fn a_tape_backwards_is_heard_backwards() {
    let all = deck(1, &format!("(drums (backwards (chop b \"{BAR}\")))"));
    let want: Vec<_> = (0..16)
        .map(|i| {
            let (at, len) = (Q::sixteenths(i as i64), Q::sixteenths(1));
            (at, len, 15 - i, vec![Edit::Reverse])
        })
        .collect();
    assert_eq!(all, want);
}
