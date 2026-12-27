//! The two worlds of breakcore that are half black metal, and the one thing
//! each does that the ear is to count: gaze opens its curtain a string at a
//! time, and war is blown open wider with every charge.

use super::black_metal::{Asked, asked};
use crate::vau::music::What;
use crate::vau::read::read;
use crate::vau::tests::Scene;
use crate::vau::{Beat, Piece, Sound, books, page_as, piece_of, play, styled};
use std::collections::{BTreeMap, BTreeSet};

const FORTY: std::ops::Range<u64> = 93_500..93_540;

/// How many strings are struck at once by both hands, at most, in a scene.
fn strings(a: &Asked, s: &Scene) -> usize {
    let mut at_once: BTreeMap<i64, BTreeSet<i32>> = BTreeMap::new();
    for b in a.within(s.from, a.end(s)) {
        if let (true, Sound::Note(p)) = (b.who == "wall" || b.who == "sky", &b.what) {
            let step = ((b.at - s.from) * 16.0 + 0.3).floor() as i64;
            at_once.entry(step).or_default().insert(p.round() as i32);
        }
    }
    at_once.values().map(BTreeSet::len).max().unwrap_or(0)
}

/// The edits that leave a phrase as it was.
fn idle(p: &Piece, a: &Asked) -> Vec<String> {
    let mut now: BTreeMap<&str, String> = BTreeMap::new();
    let mut idle = Vec::new();
    for v in &p.versions {
        let text = read("v", &v.text).unwrap()[0].to_string();
        let was = (now.insert(&v.phrase, text.clone()))
            .or_else(|| a.first(&v.phrase).map(|n| n.to_string()));
        if was == Some(text) {
            idle.push(format!("bar {}: {} changes nothing", v.from + 1.0, v.said));
        }
    }
    idle
}

/// Three storms on end, if there are: nobody hears the third.
fn three_on_end(a: &Asked) -> Option<String> {
    let storms = |w: &[Scene]| w.iter().all(|s| s.role == "full");
    (a.scenes.windows(3).any(storms)).then(|| "three storms on end".into())
}

/// Each storm has more strings than the one before (but the last, which has all
/// there were), and in a clearing there is one.
fn opens(page: String) -> Vec<String> {
    let p = piece_of("breakcore", 0, page).unwrap();
    let a = asked(&p);
    let mut wrong = Vec::new();
    wrong.extend(ends_at_home(&p, false));
    wrong.extend(three_on_end(&a));
    wrong.extend(idle(&p, &a));
    // A call goes somewhere in its third bar or its fourth.
    let line = a.first("motif").unwrap();
    let bars: Vec<String> = (line.list().unwrap().iter().skip(1))
        .map(ToString::to_string)
        .collect();
    if bars.len() != 8 || bars[..2] == bars[2..4] {
        wrong.push(format!("a call that stays where it is: {line}"));
    }
    let mut most = 1;
    let end = a.scenes.iter().rposition(|s| s.role == "full");
    for (k, s) in a.scenes.iter().enumerate() {
        let n = strings(&a, s);
        if s.role == "still" && n != 1 {
            wrong.push(format!("bar {}: {n} strings in a clearing", s.from + 1.0));
        }
        if s.role == "full" {
            if n < most || n == most && Some(k) != end {
                wrong.push(format!("bar {}: {n} strings after {most}", s.from + 1.0));
            }
            most = most.max(n);
        }
    }
    if most < 7 {
        wrong.push(format!("never more than {most} strings"));
    }
    wrong
}

/// The longest there is nobody in a scene but whoever holds, in beats.
fn silence(a: &Asked, s: &Scene) -> f64 {
    let band = |b: &&Beat| b.who != "drone" && b.who != "horn";
    let mut at: Vec<f64> = (a.within(s.from, a.end(s)).filter(band))
        .map(|b| b.at)
        .collect();
    at.push(a.end(s));
    at.sort_by(f64::total_cmp);
    let gaps = at.windows(2).map(|w| 4.0 * (w[1] - w[0]));
    gaps.fold(0.0, f64::max)
}

/// Each charge leaves a hole half as wide again as the last at the least, the
/// last of them two bars; and then the front is whole.
fn blown_open(page: String) -> Vec<String> {
    let p = piece_of("breakcore", 0, page).unwrap();
    let a = asked(&p);
    let full: Vec<&Scene> = a.scenes.iter().filter(|s| s.role == "full").collect();
    let [charges @ .., one, two] = full.as_slice() else {
        return vec![format!("{} storms", full.len())];
    };
    let mut wrong = Vec::new();
    wrong.extend(ends_at_home(&p, true));
    wrong.extend(three_on_end(&a));
    wrong.extend(idle(&p, &a));
    // Every note is written where its player has it.
    // (A test has a process of its own: nobody else writes here.)
    play::REACHED.lock().unwrap().clear();
    play::score(&crate::vau::song("page", &p.page, books::shelf).unwrap())
        .map_err(|e| e.0)
        .unwrap();
    for (who, (lo, hi), _, line) in std::mem::take(&mut *play::REACHED.lock().unwrap()) {
        let out = line.iter().filter(|n| !(lo..=hi).contains(&n.2)).count();
        if out > 0 {
            wrong.push(format!("{who} has {out} notes outside {lo} to {hi}"));
        }
    }
    let mut widest = 0.6;
    for s in charges {
        let hole = silence(&a, s);
        if hole < 1.5 * widest {
            wrong.push(format!(
                "bar {}: {hole:.1} beats of nobody after {widest:.1}",
                s.from + 1.0
            ));
        }
        widest = widest.max(hole);
    }
    if widest < 6.5 * a.keep {
        wrong.push(format!("never more than {widest:.1} beats of nobody"));
    }
    for s in [one, two] {
        let hole = silence(&a, s);
        if hole > 1.0 {
            wrong.push(format!(
                "bar {}: a hole of {hole:.1} at the end",
                s.from + 1.0
            ));
        }
    }
    wrong
}

/// Whether the last chord there is stands at home, and, asked, whether the last
/// thing heard is home and its fifth, and nothing else.
fn ends_at_home(p: &Piece, heard: bool) -> Vec<String> {
    let song = crate::vau::song("page", &p.page, books::shelf).unwrap();
    let up = |pitch: i32| (pitch - song.key).rem_euclid(12);
    let stands = song.music.events.iter().filter_map(|e| match e.what {
        What::Stands(c) => Some((e.at, up(c.root))),
        _ => None,
    });
    let mut wrong = Vec::new();
    let last = stands.max_by_key(|x| x.0).map(|x| x.1);
    if last != Some(0) {
        wrong.push(format!("its last chord is {last:?} over home"));
    }
    let notes: Vec<(f64, i32)> = (p.beats.iter())
        .filter_map(|b| match b.what {
            Sound::Note(pitch) => Some((b.at, up(pitch.round() as i32))),
            _ => None,
        })
        .collect();
    let at = notes.iter().map(|x| x.0).fold(0.0, f64::max);
    // (A hand is a hair early or late.)
    let last: Vec<i32> = (notes.iter().filter(|x| x.0 > at - 0.05))
        .map(|x| x.1)
        .collect();
    if heard && !(last.contains(&0) && last.iter().all(|up| matches!(up, 0 | 7))) {
        wrong.push(format!("the last blow is {last:?} over home"));
    }
    wrong
}

fn all_of(world: &str, asks: fn(String) -> Vec<String>) {
    let mut wrong = Vec::new();
    for n in FORTY {
        match styled("breakcore", world, n) {
            Ok(p) => wrong.extend(asks(p.page).into_iter().map(|w| format!("{n}: {w}"))),
            Err(e) => wrong.push(format!("{n}: {e}")),
        }
    }
    assert!(wrong.is_empty(), "{world}, {}: {wrong:#?}", wrong.len());
}

#[test]
fn the_curtain_of_gaze_opens_a_string_at_a_time() {
    all_of("gaze", opens);
    let page = page_as("breakcore", "gaze", FORTY.start).unwrap();
    let other = page.replacen("(strung 5 harp)", "(strung 2 harp)", 1);
    assert_ne!(page, other);
    let found = opens(other);
    assert!(
        found.iter().any(|w| w.contains("strings after")),
        "{found:?}"
    );
    // The clearing before the last two storms made a storm.
    let told = " still 0.27)";
    let page = (FORTY.map(|n| page_as("breakcore", "gaze", n).unwrap()))
        .find(|page| page.contains(told))
        .expect("a song that needs a clearing before the end");
    let found = opens(page.replacen(told, " full 0.92)", 1));
    assert!(
        found.iter().any(|w| w.contains("three storms")),
        "{found:?}"
    );
}

#[test]
fn every_charge_of_war_leaves_a_wider_hole() {
    all_of("war", blown_open);
    // (Guns that do not hear of it fire on into the hole.)
    let page = page_as("breakcore", "war", FORTY.start).unwrap();
    let other = page.replacen("(guns front hands)", "hands", 1);
    assert_ne!(page, other);
    let found = blown_open(other);
    assert!(found.iter().any(|w| w.contains("of nobody")), "{found:?}");
    // One whose crawl is on its long home note already comes down to it all the same.
    let at_home = page_as("breakcore", "war", 93_052).unwrap();
    assert_eq!(blown_open(at_home), Vec::<String>::new());
    // The still before the finale made a storm, and an end that is not home.
    for (was, is, said) in [
        (" still 0.22)", " full 0.92)", "three storms"),
        (
            "(over (chords (1 8)))",
            "(over (chords (2 8)))",
            "last chord",
        ),
    ] {
        let page = (FORTY.map(|n| page_as("breakcore", "war", n).unwrap()))
            .find(|page| page.contains(was))
            .unwrap_or_else(|| panic!("no `{was}` to break"));
        let found = blown_open(page.replacen(was, is, 1));
        assert!(found.iter().any(|w| w.contains(said)), "{was}: {found:?}");
    }
}

/// Of a war that is not let down: what keeps it from breaking off at its top.
/// The whole band strikes once together, and there is nothing after it.
fn breaks_off(p: &Piece) -> Vec<String> {
    let a = asked(p);
    let close = a.scenes.last().unwrap();
    let last = p.beats.iter().map(|b| b.at).fold(0.0, f64::max);
    let mut wrong = Vec::new();
    // (A hand is a hair early or late.)
    let who: BTreeSet<&str> = (p.beats.iter().filter(|b| b.at > last - 0.05))
        .map(|b| b.who.as_str())
        .collect();
    for name in ["drums", "saw", "wall", "bass", "horn"] {
        if !who.contains(name) {
            wrong.push(format!("the {name} is not in the last blow"));
        }
    }
    let before = (p.beats.iter().map(|b| b.at)).filter(|at| *at <= last - 0.05);
    let run = before.fold(0.0, f64::max);
    if run < close.from + 0.5 {
        wrong.push("the storm does not go on past its end".into());
    }
    if a.end(close) - last < 0.7 * a.keep {
        wrong.push("no silence after it".into());
    }
    if a.end(close) - last > 2.1 * a.keep {
        wrong.push("it is over long before it ends".into());
    }
    wrong
}

#[test]
fn half_of_the_wars_break_off_at_their_top() {
    let loud = |p: &Piece| asked(p).scenes.last().unwrap().heat >= 0.62;
    let (mut tops, mut wrong) = (0, Vec::new());
    // How many there are, and how many break off, in seven eighths and in four.
    let mut metres = BTreeMap::from([(false, (0, 0)), (true, (0, 0))]);
    for n in FORTY {
        // (All of them play: a close of half a bar is refused.)
        let p = match styled("breakcore", "war", n) {
            Ok(p) => p,
            Err(e) => {
                wrong.push(format!("{n}: {e}"));
                continue;
            }
        };
        let of = metres.entry(asked(&p).keep < 1.0).or_default();
        of.0 += 1;
        if loud(&p) {
            tops += 1;
            of.1 += 1;
            wrong.extend(breaks_off(&p).into_iter().map(|w| format!("{n}: {w}")));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(
        metres.values().all(|(all, top)| *top > 0 && top < all),
        "in seven eighths or not, how many and how many break off: {metres:?}"
    );
    assert!((13..=27).contains(&tops), "{tops} of forty");
    // One where the bass is not told of the blow is caught.
    let bass = "(low (low (low (free last-blow))))";
    let page = (FORTY.map(|n| page_as("breakcore", "war", n).unwrap()))
        .find(|page| page.contains(bass))
        .expect("a war that breaks off");
    let found = breaks_off(&piece_of("breakcore", 0, page.replacen(bass, "(rest 4)", 1)).unwrap());
    assert!(found.iter().any(|w| w.contains("the bass")), "{found:?}");
}
