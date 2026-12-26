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

/// The most drops on end.
fn drops_on_end(roles: &[&str]) -> usize {
    let drops = roles.chunk_by(|a, b| a == b).filter(|r| r[0] == "full");
    drops.map(<[&str]>::len).max().unwrap_or(0)
}

#[test]
fn there_is_a_breath_before_a_third_drop() {
    assert_eq!(drops_on_end(&["full", "full", "rise", "full"]), 2);
    assert_eq!(drops_on_end(&["still", "full", "full", "full", "close"]), 3);
    for n in SONGS {
        let (_, all) = raggacore(n);
        let roles: Vec<&str> = all.iter().map(|s| s.role.as_str()).collect();
        assert!(drops_on_end(&roles) < 3, "{n}: {roles:?}");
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
        let (all, on) = skanks(&p.beats);
        assert!(all > 100 && on == 0, "{n}: {on} of {all}");
        // (An eighth later they all would.)
        for b in &mut p.beats {
            b.at += 0.125;
        }
        assert!(skanks(&p.beats).1 > 0, "{n}: not caught");
    }
}

/// Some songs do not go away: they end hot, and in the last bar, after its
/// first beat, nobody begins anything.
#[test]
fn some_riddims_stop_dead_at_home() {
    let mut dead = 0;
    for n in SONGS {
        let (p, all) = raggacore(n);
        let last = all.last().unwrap();
        assert_eq!(last.role, "close", "{n}");
        if last.heat < 0.62 {
            continue;
        }
        dead += 1;
        let top = last.from + last.bars - 1.0;
        let after = p.beats.iter().filter(|b| b.at > top + 0.24).count();
        assert_eq!(after, 0, "{n}: somebody goes on");
        let at_the_top = |who: &str| {
            let near = |b: &&Beat| b.who == who && (b.at - top).abs() < 0.04;
            p.beats.iter().any(|b| near(&b))
        };
        assert!(
            at_the_top("bass") && at_the_top("drums"),
            "{n}: no last blow"
        );
    }
    println!("{dead} of 40 stop dead");
    assert!((6..=22).contains(&dead), "{dead} of 40 stop dead");
}
