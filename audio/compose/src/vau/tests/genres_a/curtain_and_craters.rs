//! The two worlds of breakcore that are half black metal, and the one thing
//! each does that the ear is to count: gaze opens its curtain a string at a
//! time, and war is blown open wider with every charge.

use super::black_metal::{Asked, asked, ends_at_home};
use crate::vau::read::{Node, read};
use crate::vau::tests::Scene;
use crate::vau::{Beat, Piece, Sound, page_as, piece_of, styled};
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

/// Three storms on end, if there are: nobody hears the third.
fn three_on_end(a: &Asked) -> Option<String> {
    let storms = |w: &[Scene]| w.iter().all(|s| s.role == "full");
    (a.scenes.windows(3).any(storms)).then(|| "three storms on end".into())
}

/// Each storm has more strings than the one before (but the last, which has all
/// there were), and in a clearing there is one.
fn opens(page: String) -> Vec<String> {
    let mut wrong = Vec::new();
    // (What joins two scenes is neither of them: the sky of a storm rings on into a
    // clearing, or comes up at the end of it.)
    let (plain, _) = crate::vau::tests::seams::without(&page, None);
    let p = piece_of("breakcore", 0, page).unwrap();
    wrong.extend(ends_at_home(&p, false));
    let p = piece_of("breakcore", 0, plain).unwrap();
    let a = asked(&p);
    wrong.extend(three_on_end(&a));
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
/// last of them two bars.
fn widens(a: &Asked, charges: &[&Scene]) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut widest = 0.6;
    for s in charges {
        let hole = silence(a, s);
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
    wrong
}

/// So it is written, and so it is heard: nobody who comes early to the next scene
/// fills a hole. And then the front is whole: there is no hole in its scenes, and
/// between them no more than a beat of nobody besides.
fn blown_open(page: String) -> Vec<String> {
    let (plain, _) = crate::vau::tests::seams::without(&page, None);
    let mut wrong = Vec::new();
    for (page, seamed) in [(plain, false), (page, true)] {
        let p = piece_of("breakcore", 0, page).unwrap();
        let a = asked(&p);
        let full: Vec<&Scene> = a.scenes.iter().filter(|s| s.role == "full").collect();
        let [charges @ .., one, two] = full.as_slice() else {
            return vec![format!("{} storms", full.len())];
        };
        let mut said = widens(&a, charges);
        for s in [one, two] {
            let hole = silence(&a, s);
            if hole > 1.0 + f64::from(u8::from(seamed)) {
                said.push(format!(
                    "bar {}: a hole of {hole:.1} at the end",
                    s.from + 1.0
                ));
            }
        }
        said.extend(three_on_end(&a));
        if seamed {
            said.extend(ends_at_home(&p, true));
        }
        let with = if seamed { "with its seams, " } else { "" };
        wrong.extend(said.into_iter().map(|w| format!("{with}{w}")));
    }
    wrong
}

/// A page with these ways in each of its seams.
fn all_seams(page: &str, ways: &str) -> String {
    let (mut out, mut rest) = (String::new(), page);
    while let Some(at) = rest.find("(seam ") {
        let mut deep = 0;
        let end = (rest[at..].char_indices())
            .find(|(_, c)| {
                deep += i32::from(*c == '(') - i32::from(*c == ')');
                deep == 0
            })
            .map(|(i, _)| at + i + 1)
            .unwrap();
        let said: Vec<&str> = rest[at..end].split_whitespace().take(3).collect();
        out.push_str(&format!("{}{} {ways})", &rest[..at], said.join(" ")));
        rest = &rest[end..];
    }
    out + rest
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

/// The items of a list, each as its degree and how long it is.
fn said(list: &Node) -> Vec<(Option<i64>, f64)> {
    let long = |n: &Node| {
        let text = n.to_string();
        let (a, b) = text.split_once('/').unwrap_or((&text, "1"));
        a.parse::<f64>().unwrap() / b.parse::<f64>().unwrap()
    };
    (list.list().unwrap().iter().skip(1))
        .map(|n| {
            let n = n.list().unwrap();
            (n[0].to_string().parse().ok(), long(&n[1]))
        })
        .collect()
}

/// The bars of a tune (from 0) whose first note lies a half step beside a note
/// of the chord under it, and is none of the chord.
fn rubs(mode: &str, tune: &Node, way: &Node) -> Vec<usize> {
    let steps = match mode {
        "major" => [0, 2, 4, 5, 7, 9, 11],
        "lydian" => [0, 2, 4, 6, 7, 9, 11],
        other => panic!("gaze in {other}"),
    };
    let pitch = |d: i64| steps[(d - 1).rem_euclid(7) as usize];
    let under: Vec<i64> = (said(way).into_iter())
        .flat_map(|(d, bars)| vec![d.unwrap(); bars as usize])
        .collect();
    let bars = tune.list().unwrap().iter().skip(1).enumerate();
    bars.filter(|(k, bar)| {
        let Some(note) = said(bar)[0].0.map(pitch) else {
            return false;
        };
        let root = under[k % under.len()];
        let chord = [0, 2, 4].map(|up| pitch(root + up));
        let beside = |c: &i32| matches!((note - c).rem_euclid(12), 1 | 11);
        !chord.contains(&note) && chord.iter().any(beside)
    })
    .map(|(k, _)| k)
    .collect()
}

/// A chord listens to the tune: where a bar begins, hardly ever does the one
/// lie a half step beside the other. (Now and then no chord is better.)
#[test]
fn the_chords_of_gaze_do_not_rub_against_its_tune() {
    let (mut all, mut found) = (0, Vec::new());
    for n in FORTY {
        let p = styled("breakcore", "gaze", n).unwrap();
        let key = p.page.split("(key ").nth(1).unwrap();
        let mode = key.split([' ', ')']).nth(1).unwrap().to_string();
        let a = asked(&p);
        let changes = p.versions.iter().filter(|v| v.phrase == "way");
        for at in changes.map(|v| v.from) {
            let (tune, way) = (a.now("theme", at).unwrap(), a.now("way", at).unwrap());
            all += tune.list().unwrap().len() - 1;
            for k in rubs(&mode, &tune, &way) {
                found.push(format!(
                    "{n}, bar {}: {way} under {tune}",
                    at + k as f64 + 1.0
                ));
            }
        }
    }
    println!("{} of {all} bars rub", found.len());
    assert!(all > 800 && 50 * found.len() < all, "of {all}: {found:#?}");
    // Nor does it stand still to get out of the way: song 73 did, and a listener
    // heard it.
    let p = styled("breakcore", "gaze", 73).unwrap();
    let ways = p.versions.iter().filter(|v| v.phrase == "way");
    let ways: Vec<Node> = ways
        .map(|v| read("way", &v.text).unwrap().remove(0))
        .collect();
    assert!(ways.len() > 2, "{ways:?}");
    for way in ways {
        let all = said(&way);
        let round = all.iter().zip(all.iter().cycle().skip(1));
        assert!(round.into_iter().all(|(a, b)| a.0 != b.0), "{way}");
    }
    // Planted: the third over the chord on the fourth, and the fourth over the
    // one on the first.
    let one = |text: &str| read("page", text).unwrap().remove(0);
    let tune = one("(seq (tune (4 4)) (tune (3 3/2) (5 5/2)) (tune (4 5/2) (3 3/2)) (tune (3 4)))");
    assert_eq!(rubs("major", &tune, &one("(chords (4 2) (1 2))")), [1, 2]);
    assert!(rubs("major", &tune, &one("(chords (5 2) (6 2))")).len() < 2);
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
    // (A seam in which somebody drums on through the three bars before its line: the
    // holes are filled, and it is only heard with the seams. The widest too, but where
    // a song goes straight on after it, with no seam to plant that in.)
    let mut widest = 0;
    let fills = "(op fills ('old 'new beats '...who) here
  '(leading-in ,beats (drums (loop (grid (kick \"X---X---X---X---\"))))))\n";
    for n in FORTY {
        let page = page_as("breakcore", "war", n).unwrap();
        let found = blown_open(format!("{fills}{}", all_seams(&page, "(fills 12)")));
        let (with, bare): (Vec<_>, Vec<_>) = (found.iter())
            .filter(|w| w.contains("of nobody"))
            .partition(|w| w.starts_with("with its seams"));
        assert!(!with.is_empty() && bare.is_empty(), "{n}: {found:?}");
        widest += usize::from(with.iter().any(|w| w.contains("never more than")));
    }
    println!("the widest hole is filled in {widest} of 40");
    assert!(widest > 20, "{widest} of 40");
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
