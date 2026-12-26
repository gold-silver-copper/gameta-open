//! What raggacore promises: chords off the beat, a toast that moves, a breath
//! before the third drop, and in some songs an end that stops dead.

use super::super::{Beat, Piece, Sound, styled};
use super::{Scene, scenes};
use crate::vau::read::{Node, read};

const SONGS: std::ops::Range<u64> = 95_100..95_140;

fn raggacore(n: u64) -> (Piece, Vec<Scene>) {
    let p = styled("breakcore", "raggacore", n).unwrap_or_else(|e| panic!("{e}"));
    let all = scenes(&p.page);
    (p, all)
}

/// What a phrase of a page is at first, item by item.
fn items(page: &str, phrase: &str) -> Vec<String> {
    let trees = read("page", page).unwrap();
    let named = |t: &&Node| {
        let word = t.list().and_then(|l| l.get(1)).and_then(Node::word);
        t.head() == Some("phrase") && word == Some(phrase)
    };
    let found = trees.iter().find(named).unwrap();
    let written = &found.list().unwrap()[2];
    let all = written.list().unwrap().iter().skip(1);
    all.map(Node::to_string).collect()
}

/// The most of one thing on end.
fn on_end<T: PartialEq>(all: &[T]) -> usize {
    let runs = all.chunk_by(|a, b| a == b).map(<[T]>::len);
    runs.max().unwrap_or(0)
}

fn a_toast_stands(bars: &[String], chords: &[String]) -> Option<String> {
    if on_end(bars) > 1 {
        return Some(format!("a bar is said twice running: {bars:?}"));
    }
    (on_end(chords) > 2).then(|| format!("a chord stands for three bars: {chords:?}"))
}

#[test]
fn a_toast_moves_with_its_chords() {
    let of = |s: &str| -> Vec<String> { s.chars().map(String::from).collect() };
    assert!(a_toast_stands(&of("abcbabde"), &of("11641651")).is_none());
    assert!(a_toast_stands(&of("aabcabde"), &of("11641651")).is_some());
    assert!(a_toast_stands(&of("abcbabde"), &of("11164651")).is_some());
    let wrong: Vec<String> = SONGS
        .filter_map(|n| {
            let (p, _) = raggacore(n);
            let why = a_toast_stands(&items(&p.page, "theme"), &items(&p.page, "way"))?;
            Some(format!("{n}: {why}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A stroke that is a hair late is still on its beat.
const HAIR: f64 = 0.03;

/// The most drops on end (an end that is loud is one), and the most bars at
/// the top of a song's voice.
fn without_a_breath(scenes: &[(&str, f64, f64)]) -> (usize, f64) {
    let (mut drops, mut bars, mut most) = (0, 0.0, (0, 0.0f64));
    for (role, heat, long) in scenes {
        let drop = *role == "full" || (*role == "close" && *heat >= 0.62);
        drops = if drop { drops + 1 } else { 0 };
        bars = if *heat >= 0.8 { bars + long } else { 0.0 };
        most = (most.0.max(drops), most.1.max(bars));
    }
    most
}

#[test]
fn there_is_a_breath_before_a_third_drop() {
    let full = ("full", 0.9, 8.0);
    let two = [full, full, ("rise", 0.6, 4.0), full, ("close", 0.97, 8.0)];
    assert_eq!(without_a_breath(&two), (2, 16.0));
    let three = [("still", 0.3, 8.0), full, full, ("close", 0.97, 8.0)];
    assert_eq!(without_a_breath(&three), (3, 24.0));
    for n in SONGS {
        let (_, all) = raggacore(n);
        let of = |s: &Scene| (s.role.clone(), s.heat, s.bars);
        let own: Vec<(String, f64, f64)> = all.iter().map(of).collect();
        let seen: Vec<_> = own.iter().map(|s| (s.0.as_str(), s.1, s.2)).collect();
        let (drops, bars) = without_a_breath(&seen);
        assert!(drops < 3 && bars <= 24.0, "{n}: {drops}, {bars}: {seen:?}");
    }
}

/// How many chords are struck, and how many of them on a beat.
fn skanks(beats: &[Beat]) -> (usize, usize) {
    let struck: Vec<i64> = (beats.iter())
        .filter(|b| b.who == "keys" && matches!(b.what, Sound::Note(_)))
        .map(|b| (b.at * 16.0).round() as i64)
        .collect();
    let on = struck.iter().filter(|s| s.rem_euclid(4) == 0).count();
    (struck.len(), on)
}

#[test]
fn no_chord_comes_down_on_a_beat() {
    for n in SONGS {
        let (mut p, _) = raggacore(n);
        // (But for the last stroke of all, where a song stops dead.)
        let top = p.score.chart.end.to_f64() - 1.0;
        p.beats.retain(|b| b.at < top - HAIR);
        let (all, on) = skanks(&p.beats);
        assert!(all > 100 && on == 0, "{n}: {on} of {all}");
        // (An eighth later they all would.)
        for b in &mut p.beats {
            b.at += 0.125;
        }
        assert!(skanks(&p.beats).1 > 0, "{n}: not caught");
    }
}

/// Of a song that ends loud, what is wrong with how it does: its last drop is
/// its end and its peak, and its last bar one stroke of everybody.
fn not_one_stroke(p: &Piece) -> Vec<String> {
    let all = scenes(&p.page);
    let last = &all[all.len() - 1];
    let top = p.score.chart.end.to_f64() - 1.0;
    let mut wrong = Vec::new();
    if all.iter().any(|s| s.heat > last.heat) {
        wrong.push("the end is not the peak".into());
    }
    for who in ["drums", "bass", "keys", "lead", "answer", "pad"] {
        let named = last.lines.iter().any(|l| l.head() == Some(who));
        let on = (p.beats.iter()).any(|b| b.who == who && (b.at - top).abs() < HAIR);
        if !(named && on) {
            wrong.push(format!("no {who} on the last one"));
        }
    }
    for b in p.beats.iter().filter(|b| b.at >= top + HAIR) {
        wrong.push(format!("it goes on: {} at {:.2}", b.who, b.at - top));
    }
    wrong
}

#[test]
fn a_third_of_the_riddims_stop_dead_at_home() {
    let (mut loud, mut wrong) = (Vec::new(), Vec::new());
    for n in 95_100..95_180 {
        let (p, all) = raggacore(n);
        let last = all.last().unwrap();
        assert_eq!(last.role, "close", "{n}");
        if last.heat < 0.62 {
            continue;
        }
        wrong.extend(not_one_stroke(&p).iter().map(|w| format!("{n}: {w}")));
        loud.push(p);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!((16..=36).contains(&loud.len()), "{} of 80", loud.len());
    // Players who go on over the stroke are caught.
    let ragged = loud[0].page.replace("take 7", "take 8");
    assert_ne!(ragged, loud[0].page, "nothing to break");
    let ragged = crate::vau::piece_of("breakcore", 0, ragged).unwrap();
    let said = not_one_stroke(&ragged);
    assert!(said.iter().any(|w| w.contains("goes on")), "{said:?}");
}

/// Nobody is sent out of reach, as each instrument has its own: the forty songs
/// that all styles are asked for once missed a trumpet in b.
#[test]
fn nobody_in_three_hundred_riddims_is_sent_out_of_reach() {
    let out = |p: &Piece| super::growing::every_part_is_in_reach(p);
    let mut wrong = Vec::new();
    for n in 93_000..93_300 {
        let (p, _) = raggacore(n);
        wrong.extend(out(&p).map(|w| format!("{n}: {w}")));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    // A trumpet in b is caught.
    let high = (93_000..93_300).map(|n| raggacore(n).0).find(|p| {
        p.page.contains("(lead trumpet") && p.page.contains("(key a ") && {
            let up = p.page.replace("(key a ", "(key c ");
            crate::vau::piece_of("breakcore", 0, up).is_ok_and(|p| out(&p).is_some())
        }
    });
    assert!(high.is_some(), "no key is too high for a trumpet");
}
