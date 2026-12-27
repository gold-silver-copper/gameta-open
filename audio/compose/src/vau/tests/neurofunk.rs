//! Neurofunk's own promise: what its hands stumble on in the middle of the song
//! is kept, and the finale carries it.

use super::super::{Beat, Piece, Sound, styled};
use super::scenes;
use std::collections::BTreeSet;

/// Where the snare is struck in each bar of these, in sixteenths.
fn hands(beats: &[Beat], from: usize, to: usize) -> Vec<BTreeSet<i64>> {
    let mut bars = vec![BTreeSet::new(); to - from];
    for b in beats {
        let step = (b.at * 16.0).round() as i64;
        let bar = step.div_euclid(16) - from as i64;
        if b.who == "drums" && b.what == Sound::Snare && (0..bars.len() as i64).contains(&bar) {
            bars[bar as usize].insert(step.rem_euclid(16));
        }
    }
    bars
}

/// What everybody strikes in the four bars from one, in sixteenths.
fn four(beats: &[Beat], from: usize) -> BTreeSet<(i64, &str, String)> {
    let start = 16 * from as i64;
    (beats.iter())
        .map(|b| ((b.at * 16.0).round() as i64 - start, b))
        .filter(|(step, _)| (0..64).contains(step))
        .map(|(step, b)| (step, b.who.as_str(), format!("{:?}", b.what)))
        .collect()
}

/// The strokes of a written figure.
fn strokes(figure: &str) -> BTreeSet<i64> {
    (figure.trim_matches('"').chars().enumerate())
        .filter(|(_, c)| matches!(c, 'X' | 'x'))
        .map(|(i, _)| i as i64)
        .collect()
}

/// What is wrong with a song's finale, from one bar to another, if anything.
fn wrong(kept: &str, beats: &[Beat], from: usize, to: usize) -> Option<String> {
    let kept = strokes(kept);
    if kept == BTreeSet::from([4, 12]) {
        return Some("nothing was kept".into());
    }
    let carried = (hands(beats, from, to).iter())
        .filter(|b| **b == kept)
        .count();
    if carried < 4 {
        return Some(format!("the finale has what was kept in {carried} bars"));
    }
    let fours: Vec<_> = (from..to).step_by(4).map(|k| four(beats, k)).collect();
    (fours.windows(3).any(|w| w[0] == w[1] && w[1] == w[2]))
        .then(|| "four bars come three times running".into())
}

/// A song, and from which bar to which its finale is.
fn finale(n: u64) -> (Piece, usize, usize) {
    let p = styled("breakcore", "neurofunk", n).unwrap_or_else(|e| panic!("{e}"));
    let (mut at, mut last) = (0, (0, 0));
    for s in scenes(&p.page) {
        let to = at + s.bars as usize;
        if s.role == "full" {
            last = (at, to);
        }
        at = to;
    }
    (p, last.0, last.1)
}

fn kept(p: &Piece) -> &str {
    let last = p.versions.iter().rfind(|v| v.phrase == "trip");
    last.map_or("", |v| &v.text)
}

#[test]
fn a_neurofunk_finale_carries_what_was_kept() {
    let faults: Vec<String> = (93_040..93_080)
        .filter_map(|n| {
            let (p, from, to) = finale(n);
            let why = wrong(kept(&p), &p.beats, from, to)?;
            Some(format!("{n}: {why}"))
        })
        .collect();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_neurofunk_finale_that_forgets_or_only_repeats_is_caught() {
    // The first four bars of the finale, over and over: as it was once.
    let (p, from, to) = finale(93_040);
    let mut same = Vec::new();
    for k in (0..to - from).step_by(4) {
        for b in &p.beats {
            if ((b.at * 16.0).round() as i64 - 16 * from as i64) / 64 == 0
                && b.at >= from as f64 - 0.03
            {
                let (at, who, what) = (b.at + k as f64, b.who.clone(), b.what);
                same.push(Beat { at, who, what });
            }
        }
    }
    assert!(
        wrong(kept(&p), &same, from, to)
            .unwrap()
            .contains("what was kept")
    );
    let usual = "\"----X-------X---\"";
    assert!(wrong(usual, &same, from, to).unwrap().contains("nothing"));
    // (Even one that is all what was kept.)
    let mut drill = Vec::new();
    for bar in from..to {
        for step in strokes(kept(&p)) {
            let at = bar as f64 + step as f64 / 16.0;
            drill.push(Beat {
                at,
                who: "drums".into(),
                what: Sound::Snare,
            });
        }
    }
    assert!(
        wrong(kept(&p), &drill, from, to)
            .unwrap()
            .contains("three times")
    );
}
