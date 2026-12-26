//! Thall that breaks its one riff: what it is made of, and what becomes of it.

use super::super::ground::Ground;
use super::super::music::What;
use super::super::read::{Node, read};
use super::super::{Piece, Sound, shelf, song as song_of, styled};
use std::collections::BTreeSet;

const ALL: std::ops::Range<u64> = 85_000..85_060;

fn song(n: u64) -> Piece {
    styled("thall", "riven", n).unwrap_or_else(|e| panic!("{e}"))
}

/// The bars of a riff as written: each its strokes (sixteenth and fret) and
/// how long it is.
fn bars(riff: &Node) -> Vec<(Vec<(i64, i64)>, i64)> {
    let whole = |n: &Node| n.to_string().parse::<i64>().unwrap();
    let one = |bar: &Node| {
        let (mut at, mut strokes) = (0, Vec::new());
        for s in bar.list().unwrap().iter().skip(1) {
            let l = s.list().unwrap();
            if s.head() == Some("hole") {
                at += whole(&l[1]);
            } else {
                strokes.push((at, whole(&l[1])));
                at += whole(&l[2]);
            }
        }
        (strokes, at)
    };
    riff.list().unwrap().iter().skip(1).map(one).collect()
}

fn phrase(p: &Piece, name: &str) -> Node {
    let trees = read("page", &p.page).unwrap();
    let named = |t: &&Node| t.list().is_some_and(|l| l[1].word() == Some(name));
    trees.iter().find(named).unwrap().list().unwrap()[2].clone()
}

/// The sixteenths of the song `who` strikes (hands are a little late).
fn struck(p: &Piece, who: &str, what: fn(&Sound) -> bool) -> BTreeSet<i64> {
    (p.beats.iter().filter(|b| b.who == who && what(&b.what)))
        .map(|b| (b.at * 16.0 - 0.02).round() as i64)
        .collect()
}

#[test]
fn a_riven_song_breaks_one_riff_and_ends_with_it() {
    let mut said = Vec::new();
    for n in ALL {
        let p = song(n);
        let first = bars(&phrase(&p, "first-riff"));
        assert!(!p.page.contains("other-"), "{n}: a way prepared in advance");
        let became: Vec<_> = (p.versions.iter())
            .filter(|v| v.phrase == "riff")
            .map(|v| (bars(&read("v", &v.text).unwrap()[0]), v))
            .collect();
        for riff in became.iter().map(|b| &b.0).chain([&first]) {
            assert_eq!(riff.len(), 4, "{n}");
            assert!(
                riff.iter().all(|b| b.1 == 16 && !b.0.is_empty()),
                "{n}: {riff:?}"
            );
            assert_eq!(riff[0].0[0].0, 0, "{n}: nobody on the one");
        }
        // (Whatever it is told, it is another riff for it; and between one
        // homecoming and the next it only ever loses.)
        let strokes = |riff: &[(Vec<_>, i64)]| riff.iter().map(|b| b.0.len()).sum::<usize>();
        let mut was = &first;
        let mut read_as = phrase(&p, "first-riff").to_string();
        for (k, (riff, v)) in became.iter().enumerate() {
            // (A stroke that rings is another than one that is choked.)
            let now = read("v", &v.text).unwrap()[0].to_string();
            assert_ne!(now, read_as, "{n}: rewritten {k} and still the same");
            read_as = now;
            let home = v.said.contains("first-riff");
            assert!(home || strokes(riff) <= strokes(was), "{n}: {k} mends it");
            was = riff;
        }
        // (The first break is heard while the riff is new.)
        assert!(
            became[0].1.from < 13.0,
            "{n}: whole to bar {}",
            became[0].1.from
        );
        // (Then one last blow is all that comes after it is home.)
        let ((ended, blow), rest) = became.split_last().unwrap();
        assert!(blow.said.contains("ended") && ended[3].0 == [(0, 1)], "{n}");
        let ((whole, home), last) = rest.split_last().unwrap();
        assert!(home.said.contains("first-riff"), "{n}: never home");
        // (And at the end less than half of it is left.)
        let ruin = strokes(&last.last().unwrap().0);
        assert!(
            2 * ruin < strokes(&first),
            "{n}: {ruin} of {}",
            strokes(&first)
        );
        assert_eq!(whole[..3], first[..3], "{n}: it does not come back");
        said.push(whole[3] == first[3]);
        // (The tune is moved once at the most, and comes home.)
        let line: Vec<_> = p.versions.iter().filter(|v| v.phrase == "line").collect();
        assert!(matches!(line.len(), 0 | 2), "{n}: {}", line.len());
        if let Some(v) = line.last() {
            let home = read("v", &v.text).unwrap()[0].to_string();
            assert_eq!(home, phrase(&p, "first-line").to_string(), "{n}");
        }
    }
    // (Some come back whole and some with the scar.)
    assert!(said.contains(&true) && said.contains(&false));
}

#[test]
fn feet_and_low_end_strike_what_the_hand_strikes() {
    for n in ALL {
        let p = song(n);
        let secs = 240.0 / p.score.chart.bpm.get();
        let long = p.score.chart.end.to_f64() * secs;
        assert!((90.0..215.0).contains(&long), "{n}: {long:.0} s");
        let hand = struck(&p, "guitars", |s| matches!(s, Sound::Note(_)));
        let kick = struck(&p, "drums", |s| *s == Sound::Kick);
        // (In every bar the feet play, they strike what the hand does: no
        // more and no less.)
        let feet: BTreeSet<i64> = kick.iter().map(|k| k / 16).collect();
        let theirs: BTreeSet<i64> = (hand.iter().copied())
            .filter(|h| feet.contains(&(h / 16)))
            .collect();
        assert!(feet.len() >= 16 && kick == theirs, "{n}");
        assert!(
            quiet(&p) * secs <= 2.0,
            "{n}: silent {:.2} s",
            quiet(&p) * secs
        );
    }
}

/// Forty songs go at least thirty-six ways (bars, role and players of each
/// scene),
/// and their roles alone come in many orders.
#[test]
fn no_two_riven_songs_go_the_same_way() {
    let (mut ways, mut roles) = (BTreeSet::new(), BTreeSet::new());
    for n in 85_000..85_040 {
        let p = song(n);
        let trees = read("page", &p.page).unwrap();
        let song = trees.iter().find(|t| t.head() == Some("song")).unwrap();
        let (mut way, mut role) = (Vec::new(), Vec::new());
        for s in song.list().unwrap() {
            if s.head() != Some("section") {
                continue;
            }
            let l = s.list().unwrap();
            let not_played = ["over", "out", "breath", "at", "rewrite"];
            let who: BTreeSet<&str> = (l[4..].iter().filter_map(Node::head))
                .filter(|h| !not_played.contains(h))
                .collect();
            way.push(format!("{} {} {who:?}", l[1], l[2]));
            role.push(l[2].to_string());
        }
        ways.insert(way.join("|"));
        roles.insert(role.join(" "));
    }
    println!("{} ways, {} orders of roles", ways.len(), roles.len());
    assert!(ways.len() >= 36, "{} ways of 40", ways.len());
    assert!(roles.len() >= 20, "{} orders of roles of 40", roles.len());
}

/// The tune is heard as it is written, and what leans in it is of its chord
/// (but for the odd fifth or third the key has another way).
#[test]
fn a_riven_tune_agrees_with_its_chords() {
    let (mut leant, mut off, mut sung) = (0, 0, 0);
    for n in ALL {
        let p = song(n);
        let s = song_of("page", &p.page, shelf).unwrap();
        let chords: Vec<_> = (s.music.events.iter())
            .filter_map(|e| match e.what {
                What::Stands(c) => Some((e.at, c)),
                _ => None,
            })
            .collect();
        // (And the last blow falls on the chord the song is at home on.)
        let last = chords.iter().max_by_key(|c| c.0).unwrap().1;
        assert_eq!((last.root - s.key).rem_euclid(12), 0, "{n}: ends away");
        for e in s
            .music
            .events
            .iter()
            .filter(|e| e.part.as_deref() == Some("lead"))
        {
            let What::Note { pitch, .. } = e.what else {
                continue;
            };
            sung += 1;
            if Ground::leans(e.at, e) {
                let under = chords.iter().filter(|c| c.0 <= e.at).max_by_key(|c| c.0);
                leant += 1;
                off += usize::from(!under.unwrap().1.has(pitch));
            }
        }
    }
    println!("{sung} notes, {leant} lean, {off} off their chord");
    assert!(20 * off <= leant, "{off} of {leant} off their chord");
}

/// The hands are the clock: snare on three in every bar the feet play, and
/// whatever falls after a climb lands on a kick.
#[test]
fn the_hands_go_on_over_the_holes() {
    for n in ALL {
        let p = song(n);
        let kick = struck(&p, "drums", |s| *s == Sound::Kick);
        let snare = struck(&p, "drums", |s| *s == Sound::Snare);
        let bars: BTreeSet<i64> = kick.iter().map(|k| k / 16).collect();
        let bare: Vec<_> = (bars.iter())
            .filter(|b| !snare.contains(&(*b * 16 + 8)))
            .collect();
        assert!(bare.is_empty(), "{n}: no snare on three in {bare:?}");
        // (Where feet begin again after bars without.)
        for b in bars.iter().filter(|b| !bars.contains(&(*b - 1))) {
            assert!(kick.contains(&(b * 16)), "{n}: bar {b} lands on nothing");
        }
    }
}

/// The longest nobody at all sounds, in bars, before the last bar.
fn quiet(p: &Piece) -> f64 {
    let s = song_of("page", &p.page, shelf).unwrap();
    let mut heard: Vec<(f64, f64)> = (s.music.events.iter())
        .filter(|e| matches!(e.what, What::Note { .. } | What::Hit { .. }))
        .map(|e| (e.at.to_f64(), e.at.to_f64() + e.len.to_f64()))
        .collect();
    heard.sort_by(|a, b| a.0.total_cmp(&b.0));
    let last = s.music.len.0.to_f64() - 1.0;
    let (mut upto, mut most) = (0.0f64, 0.0f64);
    for (at, end) in heard {
        most = most.max(at.min(last) - upto);
        upto = upto.max(end);
    }
    most.max(last - upto)
}
