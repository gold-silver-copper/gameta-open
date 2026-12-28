//! What a player turns while playing: from the page to the score, and out of
//! the instrument.

use super::super::super::play::{Instrument, instrument, instruments};
use super::super::super::turned::{knobs, listed};
use super::super::super::{Piece, piece_of};
use super::{lit, versions_of};
use crate::pattern::measure;
use crate::pattern::time::Q;
use std::collections::BTreeMap;
use synth::instruments::words;
use synth::song::PortSpec;

fn of(players: &str, phrases: &str, sections: &str) -> Result<Piece, String> {
    let page = format!(
        "(use \"forms\") {phrases}
         (song t (bpm 120) (key d minor) (players {players}) {sections})"
    );
    piece_of("test", 0, page)
}

/// Where `word` is at each of these beats, in the first part it is turned in.
fn at(p: &Piece, word: &str, beats: &[f64]) -> Vec<f32> {
    let line = (0..p.score.parts().len())
        .flat_map(|k| p.score.turned(k))
        .find(|t| t.word == word)
        .unwrap_or_else(|| panic!("nobody turns {word}"));
    let to = |b: &f64| Q::bars((b * 64.0) as i64).over(Q::bars(256)).unwrap();
    beats.iter().map(|b| line.at(to(b)).unwrap()).collect()
}

fn near(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.02)
}

#[test]
fn a_gesture_is_where_its_list_says_beat_by_beat() {
    let bowing = "(phrase bowing (shape 0.6 1.6 - (0.5 1.5)))";
    let line = "(section 2 full (lead (shaped bow-force bowing (tune (1 8)))))";
    let p = of("(lead cello (bow-force 1.2))", bowing, line).unwrap();
    // (In the middle of each beat; `-` is the player's own; round again.)
    let got = at(&p, "bow-force", &[0.5, 1.5, 2.5, 3.0, 3.5, 4.5]);
    assert!(near(&got, &[0.6, 1.6, 1.2, 0.5, 1.0, 0.6]), "{got:?}");
    // It is there as the beat begins, and left just before the next.
    let got = at(&p, "bow-force", &[1.0, 2.0, 0.9375]);
    assert!(near(&got, &[1.6, 1.2, 0.6]), "{got:?}");
    // Each is lit while it lasts, where it stands.
    let shown: Vec<(f64, String)> = (p.lit.iter())
        .filter(|l| l.from < 1.0)
        .map(|l| (4.0 * l.from, lit(&p, l)))
        .filter(|l| ["0.6", "1.6", "-", "(0.5 1.5)"].contains(&l.1.as_str()))
        .collect();
    let items: Vec<&str> = shown.iter().map(|s| s.1.as_str()).collect();
    assert_eq!(items, ["0.6", "1.6", "-", "(0.5 1.5)"]);
    // Four beats each.
    let slow = "(section 2 full (lead (shaped (bow-force 4) bowing (tune (1 8)))))";
    let p = of("(lead cello)", bowing, slow).unwrap();
    let got = at(&p, "bow-force", &[0.5, 3.0, 4.5]);
    assert!(near(&got, &[0.6, 0.6, 1.6]), "{got:?}");
}

/// The note's own is before the gesture's, that before the player's, and a page
/// that says nothing turns nothing.
#[test]
fn the_nearer_one_wins() {
    let line = "(section 1 full (lead (shaped vibrato (shape 2 - 2 2) (tune (1 1) (2 1) (3 1 (vibrato 0)) (4 1 (vibrato (1 3)))))))";
    let p = of("(lead cello (vibrato 0.5))", "", line).unwrap();
    let got = at(&p, "vibrato", &[0.5, 1.5, 2.5, 3.5]);
    assert!(near(&got, &[2.0, 0.5, 0.0, 2.0]), "{got:?}");
    let plain = "(section 1 full (lead (tune (1 4))))";
    let none = of("(lead cello)", "", plain).unwrap();
    let own = of("(lead cello (vibrato 1))", "", plain).unwrap();
    assert!((0..none.score.parts().len()).all(|k| none.score.turned(k).is_empty()));
    assert!(none.score == own.score);
    let less = of("(lead cello (vibrato 0.5))", "", plain).unwrap();
    assert!(none.score != less.score);
}

#[test]
fn a_gesture_is_rewritten_like_any_riff() {
    let of_edit = |edit: &str| {
        let p = of(
            "(lead cello)",
            "(phrase bowing (shape 0.6 1 1.4 (1.4 0.6)))",
            &format!(
                "(section 1 full (rewrite bowing {edit}) (lead (shaped bow-force bowing (tune (1 4)))))"
            ),
        )
        .unwrap();
        versions_of(&p, "bowing")[0]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    assert_eq!(of_edit("turned-round"), "(shape 1 1.4 (1.4 0.6) 0.6)");
    assert_eq!(of_edit("(traded 1 3)"), "(shape 1.4 1 0.6 (1.4 0.6))");
    assert_eq!(of_edit("(said-twice 2)"), "(shape 0.6 1 1 1.4 (1.4 0.6))");
    assert_eq!(of_edit("(piece-at 4 '-)"), "(shape 0.6 1 1.4 -)");
}

#[test]
fn what_is_not_there_is_refused_where_it_stands() {
    let play = |s: &str| format!("(section 1 full (lead {s}))");
    let tune = "(tune (1 4))";
    for (player, line, said) in [
        (
            "cello (bow-force 3)",
            play(tune),
            "lead's bow-force goes from 0.4 to 2.2, not 3",
        ),
        (
            "cello (palm 1)",
            play(tune),
            "there are bright, bow-force, bow-place, vibrato, mute, vibrato-speed, unsteady, attack, age, box, box-bright, box-ring, slide, string",
        ),
        (
            "clean (drive 6)",
            play(tune),
            "there are bright, ring, palm, pick-place, pick-hardness, slide, vibrato, feedback",
        ),
        (
            "cello",
            play("(shaped bow-force (shape 1 9) (tune (1 4)))"),
            "goes from 0.4 to 2.2, not 9",
        ),
        (
            "cello",
            play("(shaped palm (shape 1) (tune (1 4)))"),
            "lead has no `palm` to turn",
        ),
        (
            "cello",
            play("(tune (1 4 (palm 1)))"),
            "lead has no `palm` to turn",
        ),
        (
            "cello",
            play("(shaped bow-force (tune (1 4)) (tune (1 4)))"),
            "is no shape",
        ),
        (
            "cello",
            play("(shaped bow-force (rates 1 2) (tune (1 4)))"),
            "only a mouth is swung",
        ),
        (
            "cello",
            play("(shaped (bow-force 0) (shape 1) (tune (1 4)))"),
            "each lasts from 1/8",
        ),
        ("cello", play("(shape 1 2)"), "is how something is turned"),
        (
            "cello",
            "(section 1 full (shaped wibble (shape 2) (lead (tune (1 4)))))".into(),
            "not round them: (lead (shaped ...))",
        ),
        (
            "cello) (other viola",
            "(section 1 full (shaped bow-force (shape 2) (lead (tune (1 4))) (other (tune (1 4)))))".into(),
            "not round them: (lead (shaped ...))",
        ),
        (
            "smooth-growl",
            "(section 1 full (wobbled (rates 1) (lead (tune (1 4)))))".into(),
            "not round them: (lead (wobbled ...))",
        ),
    ] {
        let e = of(&format!("(lead {player})"), "", &line).err();
        let e = e.unwrap_or_else(|| panic!("{player} {line} is played"));
        assert!(
            e.contains(said) && e.contains("page:"),
            "{player} {line}: {e}"
        );
    }
}

/// A mouth is swung by the same word, and is what it was by its own.
#[test]
fn a_mouth_is_one_more_thing_that_is_turned() {
    let of = |line: &str| {
        let sections = format!("(section 2 full (wub {line}))");
        of("(wub wobble)", "(phrase sway (rates 1 2 0 -))", &sections).unwrap()
    };
    let tune = "(low (low (tune (1 8))))";
    let own = of(&format!("(wobbled sway {tune})"));
    assert!(own.score == of(&format!("(shaped mouth sway {tune})")).score);
    let held = of(&format!("(shaped mouth (shape 0 0.5 1 -) {tune})"));
    assert!(held.score != own.score);
    crate::pattern::lower::lower(&held.score).unwrap();
}

/// Every word on every instrument: it is spelt and explained, it is in reach
/// where it is by itself, no other setting or mark has its name, and one that
/// two instruments have means the same on both.
#[test]
fn a_word_means_one_thing_on_every_instrument() {
    let others = [
        "level",
        "pan",
        "wide",
        "room",
        "echo",
        "place",
        "cut",
        "tape",
        "top",
        "skins",
        "mics",
        "feet",
        "afterimage",
        "bend",
        "hard",
        "soft",
        "short",
        "joined",
    ];
    let mut wrong = Vec::new();
    let mut said: BTreeMap<&str, (String, &str)> = BTreeMap::new();
    let mut many = 0;
    for name in instruments() {
        let Some((i, _)) = instrument(&name) else {
            continue;
        };
        for k in knobs(i) {
            many += 1;
            wrong.extend(words::fault(k).map(|w| format!("{name}: {w}")));
            if !(k.lo <= k.least && k.least < k.hi && (k.lo..=k.hi).contains(&k.default)) {
                wrong.push(format!("{name}: {} is not in its own reach", k.word));
            }
            let strips = crate::vau::strip::WORDS.iter().any(|w| w.0 == k.word);
            if strips || others.contains(&k.word) {
                wrong.push(format!(
                    "{name}: `{}` is a player's setting already",
                    k.word
                ));
            }
            let means = words::says(k);
            let (first, was) = said.entry(k.word).or_insert((name.clone(), means));
            if *was != means {
                wrong.push(format!(
                    "`{}` is one thing on {first}, another on {name}",
                    k.word
                ));
            }
        }
        assert_eq!(listed(i).len(), knobs(i).len());
    }
    wrong.sort();
    wrong.dedup();
    println!(
        "{many} on {} instruments, {} words",
        instruments().len(),
        said.len()
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(said.contains_key("bow-force") && said.contains_key("breath"));
}

/// The loudest corner in it: how far a sample is from the line through its
/// neighbours.
fn corner(x: &[f32]) -> f32 {
    let of = |w: &[f32]| (w[4] - 2.0 * w[2] + w[0]).abs();
    x.windows(5).map(of).fold(0.0, f32::max)
}

fn loud(x: &[f32]) -> f64 {
    (x.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

/// What is asked: each word, of the first three instruments of a kind that have
/// it, in their order. (Many rows are one instrument.)
fn asked() -> Vec<(String, Instrument, &'static PortSpec)> {
    let mut all = Vec::new();
    let mut done: Vec<String> = Vec::new();
    for name in instruments() {
        let Some((i, _)) = instrument(&name) else {
            continue;
        };
        for k in knobs(i) {
            let kind = match i {
                Instrument::Sound(s) => format!("{:?}", std::mem::discriminant(&s)),
                Instrument::Kit(k) if k.is_acoustic() => "KitAcoustic".to_owned(),
                Instrument::Kit(_) => "KitMachine".to_owned(),
                other => format!("{:?}", std::mem::discriminant(&other)),
            };
            let key = format!("{} {kind}", k.word);
            if done.iter().filter(|d| **d == key).count() >= 3 {
                continue;
            }
            done.push(key);
            all.push((name.clone(), i, k));
        }
    }
    assert!(done.len() > 8, "{done:?}");
    all
}

/// Every word on every instrument is heard at one of its ends or the other,
/// is sound at both, and does not click when it is swept from end to end and
/// put from one to the other. (Asked in [`PARTS`], for the clock: the parts
/// together ask all of them.)
fn heard_and_no_click(part: usize) {
    let mut wrong = Vec::new();
    for (name, i, k) in asked().into_iter().skip(part).step_by(PARTS) {
        // (What says how another word is done is heard while that is: how quick
        // a swing is that by itself does not swing, and where a voice sings.
        // The one word is turned with the other drawn.)
        let swing = (k.word.strip_suffix("-speed"))
            .and_then(|w| (knobs(i).into_iter()).find(|k| k.word == w))
            .map_or(String::new(), |k| match k.default == 0.0 {
                true => format!("({} 0.5)", k.word),
                false => format!("({} {})", k.word, k.hi.min(3.0)),
            });
        let swing = match k.word {
            "sung-at" => "(sing 1)".to_owned(),
            // (Reeds are spread where there are some to spread.)
            "spread" if knobs(i).iter().any(|k| k.word == "musette") => "(musette 1)".to_owned(),
            // (Strings nobody struck answer once the dampers are off them.)
            "sympathy" => "(pedal 1)".to_owned(),
            _ => swing,
        };
        let played = |tune: &str, set: &str, shape: &str| -> Vec<f32> {
            let line = match shape {
                "" => tune.to_owned(),
                _ => format!("(shaped {} {shape} {tune})", k.word),
            };
            let line = format!("(section 2 full (it {line}))");
            let p = of(&format!("(it {name} {swing} {set})"), "", &line)
                .unwrap_or_else(|e| panic!("{name} {}: {e}", k.word));
            measure::render(&p.score, 0.5).unwrap_or_else(|e| panic!("{name} {}: {e}", k.word))
        };
        // (One pair is joined: what is done between two notes is asked too.)
        let own_tune = match i {
            Instrument::Kit(_) => {
                r#"(grid (kick "X---X---") (snare "--X---X-") (hats "x-x-x-x-") (crash "X-------")
                    (tom1 "---X----") (tom3 "-----X--") (clap "-------X"))"#
            }
            Instrument::Noise(_) => "(rise 2)",
            _ => "(tune (1 1) (3 1 joined) (5 2) (4 4))",
        };
        let render = |set: &str, shape: &str| played(own_tune, set, shape);
        let plain = render("", "");
        let ends = [k.least, k.hi].map(|x| render(&format!("({} {x})", k.word), ""));
        let (lo, hi) = (k.least, k.hi);
        let swept = render("", &format!("(shape ({lo} {hi}) {lo} {hi} -)"));
        // (The player's own, asked for, is what it is unasked.)
        if render("", "(shape -)") != plain {
            wrong.push(format!("{name}: {} by itself is not as without it", k.word));
        }
        let all = [&plain, &ends[0], &ends[1], &swept];
        if all.iter().any(|x| x.iter().any(|x| !x.is_finite())) {
            wrong.push(format!("{name}: {} makes what is no number", k.word));
            continue;
        }
        let apart = |x: &[f32]| {
            let off: Vec<f32> = x.iter().zip(&plain).map(|(a, b)| a - b).collect();
            loud(&off) / loud(&plain).max(1e-9)
        };
        let mut heard = ends.iter().map(|e| apart(e)).fold(0.0, f64::max);
        // (An end may be what this tune cannot have: a string too low.)
        for third in [1.0, 2.0] {
            if heard < 0.02 {
                let x = lo + (hi - lo) * third / 3.0;
                heard = apart(&render(&format!("({} {x})", k.word), ""));
            }
        }
        // (Or it is heard only on the way from a note to one joined to it.)
        if heard < 0.02 && !matches!(i, Instrument::Kit(_) | Instrument::Noise(_)) {
            let line = "(tune (1 2) (5 2 joined) (3 4 joined))";
            let ends = [lo, hi].map(|x| played(line, &format!("({} {x})", k.word), ""));
            let off: Vec<f32> = ends[0].iter().zip(&ends[1]).map(|(a, b)| a - b).collect();
            heard = loud(&off) / loud(&ends[0]).max(1e-9);
        }
        if heard < 0.02 {
            wrong.push(format!("{name}: {} does nothing ({heard:.4})", k.word));
        }
        let usual = corner(&plain).max(corner(&ends[0])).max(corner(&ends[1]));
        let by = corner(&swept) / usual.max(1e-6);
        println!("{name} {}: apart {heard:.3}, corner {by:.2}", k.word);
        if by > 2.5 {
            wrong.push(format!(
                "{name}: {} clicks when it is swept ({by:.1})",
                k.word
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

const PARTS: usize = 6;

macro_rules! parts {
    ($($name:ident $part:literal)*) => {
        $(#[test]
        fn $name() {
            heard_and_no_click($part);
        })*

        /// None is left out.
        #[test]
        fn every_part_is_asked() {
            assert_eq!([$($part),*], std::array::from_fn::<usize, PARTS, _>(|k| k));
        }
    };
}

parts! {
    all_that_is_turned_is_heard_and_nothing_clicks_0 0
    all_that_is_turned_is_heard_and_nothing_clicks_1 1
    all_that_is_turned_is_heard_and_nothing_clicks_2 2
    all_that_is_turned_is_heard_and_nothing_clicks_3 3
    all_that_is_turned_is_heard_and_nothing_clicks_4 4
    all_that_is_turned_is_heard_and_nothing_clicks_5 5
}

/// The measure hears a click that is planted.
#[test]
fn a_planted_click_is_found() {
    let p = of("(it cello)", "", "(section 1 full (it (tune (1 4))))").unwrap();
    let mut x = measure::render(&p.score, 0.5).unwrap();
    let was = corner(&x);
    let loudest = x.iter().fold(0.0f32, |a, b| a.max(b.abs()));
    let half = x.len() / 2;
    x[half..].iter_mut().for_each(|x| *x += 0.3 * loudest);
    assert!(corner(&x) > 2.5 * was, "{} {was}", corner(&x));
}

/// A part planned ahead obeys the hand: a light bow and a hard one are two
/// sounds, and one that leans in within a note goes from the one to the other.
#[test]
fn a_cellist_plans_with_what_is_turned() {
    let of_force = |shape: &str| -> Vec<f64> {
        let line = format!("(section 2 full (it (shaped bow-force {shape} (tune (1 8)))))");
        let p = of("(it cello)", "", &line).unwrap();
        let x = measure::render(&p.score, 0.5).unwrap();
        // (Its top against all of it, beat by beat, of half a second.)
        let beat = x.len() / 8;
        (0..8)
            .map(|b| {
                let own = &x[b * beat..(b + 1) * beat];
                let high: Vec<f32> = own.windows(3).map(|w| w[2] - w[0]).collect();
                loud(&high) / loud(own).max(1e-9)
            })
            .collect()
    };
    let say = |what: &str| for force in [0.35f32, 0.5, 0.7, 1.0, 1.4, 2.0, 2.8] {
        let line = format!("(section 2 full (it (shaped bow-force (shape {force}) (tune (1 8)))))");
        let p = of("(it cello)", "", &line).unwrap();
        let x = measure::render(&p.score, 0.5).unwrap();
        let mono: Vec<f32> = x.as_chunks::<2>().0.iter().map(|c| 0.5 * (c[0] + c[1])).collect();
        let part = &mono[mono.len() / 8..mono.len() * 7 / 8];
        let bands: Vec<(f32, f32)> = [30.0f32, 100.0, 200.0, 400.0, 800.0, 1600.0, 3200.0, 6400.0, 12800.0].windows(2).map(|w| (w[0], w[1])).collect();
        let p = dsp::measure::band_power(part, 44_100.0, 8192, 4096, &bands);
        let b = of_force(&format!("(shape {force})"));
        println!("FC {what} force {force}: bright {:.3} level {:.1} bands {}", b[1..7].iter().sum::<f64>() / 6.0, 10.0 * p.iter().sum::<f32>().log10(), p.iter().map(|p| format!("{:.1}", 10.0 * (p / p.max(1e-20) * p).max(1e-20).log10())).collect::<Vec<_>>().join(" "));
    };
    for (what, set) in [("new", [1.0f32, 1.0, 1.0]), ("no-node", [0.0, 1.0, 1.0]), ("old-speed", [1.0, 0.75, 1.0]), ("no-arm", [1.0, 1.0, 0.0]), ("no-node-no-arm", [0.0, 1.0, 0.0])] {
        for (t, v) in dsp::cello::size::TRY.iter().zip(set) { t.store(v.to_bits(), std::sync::atomic::Ordering::Relaxed); }
        say(what);
    }
    panic!("bench");
}

/// Cut anywhere, a gesture goes on from where it is, and no faster: through a
/// window of the music, a take too short for its last item, a rewriting in the
/// middle of a section, and into a silence.
#[test]
fn a_gesture_that_is_cut_goes_on_as_it_went() {
    let of = |bars: i64, lines: &str| {
        let line = format!("(section {bars} full {lines})");
        of("(lead cello)", "(phrase theme (tune (1 8)))", &line)
            .unwrap_or_else(|e| panic!("{lines}: {e}"))
    };
    // (Over eight beats from 0.5 to 2.)
    let long = "(shaped (bow-force 8) (shape (0.5 2)) theme)";
    let whole = [0.6875, 1.0625, 1.4375, 1.8125];
    let at_odd = |p: &Piece, n: usize| {
        let beats: Vec<f64> = (0..n).map(|k| 2.0 * k as f64 + 1.0).collect();
        at(p, "bow-force", &beats)
    };
    let all = at_odd(&of(2, &format!("(lead {long})")), 4);
    assert!(near(&all, &whole), "whole: {all:?}");
    for (lines, want) in [
        (format!("(lead (through 0 1 {long}))"), &whole[..2]),
        (format!("(lead (through 1 2 {long}))"), &whole[2..]),
        (
            "(lead (shaped (bow-force 8) (shape (0.5 2)) (tune (1 4))))".to_owned(),
            &whole[..2],
        ),
    ] {
        let got = at_odd(&of(1, &lines), 2);
        assert!(near(&got, want), "{lines}: {got:?}");
    }
    let turned = of(
        2,
        &format!("(lead {long}) (at 2 (rewrite theme (as (quote (tune (3 8))))))"),
    );
    let got = at_odd(&turned, 4);
    assert!(near(&got, &whole), "rewritten: {got:?}");
    let hushed = of(2, &format!("(lead {long}) (at 2 (silence 4))"));
    let got = at_odd(&hushed, 2);
    assert!(near(&got, &whole[..2]), "into a silence: {got:?}");
    let sent_out = of(2, &format!("(lead {long}) (out 4 lead)"));
    let got = at_odd(&sent_out, 2);
    assert!(near(&got, &whole[..2]), "sent out: {got:?}");
}

/// What a note says of itself is its own, though another sounds with it.
#[test]
fn a_mark_is_of_its_own_note_alone() {
    let of = |who: &str, a: &str, b: &str| {
        let line = format!("(section 1 full (lead (par (tune (1 4{a})) (tune (5 4{b})))))");
        let p = of(&format!("(lead {who})"), "", &line).unwrap();
        measure::render(&p.score, 0.5).unwrap()
    };
    for (who, still, wide) in [
        ("cello", " (vibrato 0)", " (vibrato 4)"),
        ("choir", " (vibrato 0)", " (vibrato 4)"),
    ] {
        // (Two alike, two otherwise, and each way round: four sounds.)
        let all = [
            of(who, still, still),
            of(who, still, wide),
            of(who, wide, still),
            of(who, wide, wide),
        ];
        for i in 0..4 {
            for j in 0..i {
                let off: Vec<f32> = all[i].iter().zip(&all[j]).map(|(a, b)| a - b).collect();
                let apart = loud(&off) / loud(&all[j]);
                assert!(apart > 0.02, "{who}: {i} and {j} are one ({apart:.4})");
            }
        }
    }
}

/// Many short items over a long section are drawn in no time: a page that asks
/// for them must not stop whoever opens it.
#[test]
fn a_long_gesture_of_short_items_is_drawn_at_once() {
    let of = |bars: i64| {
        let line = format!(
            "(section {bars} full (lead (shaped (bow-force 1/8) (shape 0.5 2) (loop (tune (1 4))))))"
        );
        let from = std::time::Instant::now();
        of("(lead cello)", "", &line).unwrap();
        from.elapsed().as_secs_f64()
    };
    let (short, long) = (of(50), of(400));
    println!("50 bars {short:.2} s, 400 bars {long:.2} s");
    assert!(
        long < 24.0 * short.max(0.02),
        "{short:.2} s, and eight times as long {long:.2} s"
    );
}

/// Every note a cello is given by a line: when, how long, whether it is joined and
/// whether it is short.
fn bowed(line: &str) -> Result<Vec<(f64, f64, bool, bool)>, String> {
    let page = format!(
        "(use \"rewriting\") (song t (bpm 90) (key d minor) (players (lead cello))
         (section 2 full (lead {line})))"
    );
    let song = crate::vau::song("page", &page, crate::vau::shelf).map_err(|e| e.to_string())?;
    let of = |e: &crate::vau::music::Event| match e.what {
        crate::vau::music::What::Note { joined, short, .. } => {
            Some((16.0 * e.at.to_f64(), 16.0 * e.len.to_f64(), joined, short))
        }
        _ => None,
    };
    Ok(song.music.events.iter().filter_map(of).collect())
}

/// `~` leans on a note again within its bow: joined to what rings, and as long as
/// written. An `x` begins a bow, whatever the tune was slurred to.
#[test]
fn a_leaned_stroke_is_under_the_bow_of_the_one_before() {
    let long = "(tune (1 8))";
    let got = bowed(&format!(
        "(pulse \"x---~---~-------|X-~~x~--........\" {long})"
    ))
    .unwrap();
    let want = [
        (0.0, 4.0, false, false),
        (4.0, 4.0, true, false),
        (8.0, 8.0, true, false),
        (16.0, 2.0, false, false),
        (18.0, 1.0, true, false),
        (19.0, 1.0, true, false),
        (20.0, 1.0, false, false),
        (21.0, 3.0, true, false),
    ];
    assert_eq!(got, want);
    // Over a change of note the bow goes on; what `=` lets through ends there.
    let two = "(tune (1 2) (3 2 joined) (1 4))";
    let got = bowed(&format!(
        "(pulse \"x-------~-------|=---~-----------\" {two})"
    ))
    .unwrap();
    let joined: Vec<bool> = got.iter().map(|n| n.2).collect();
    assert_eq!(joined, [false, true, false, true]);
    assert_eq!((got[2].1, got[3].1), (4.0, 12.0));
    assert!(
        bowed(&format!("(pulse \"x-------\" {two})"))
            .unwrap()
            .iter()
            .all(|n| !n.2)
    );
    // With nothing to lean on it is refused, and it is said what to write.
    for (steps, tune) in [
        ("~---x---", long),
        ("x-..~---", long),
        ("--------~-------", long),
        ("x---x---x---~---", "(tune (1 2) (- 1) (1 5))"),
    ] {
        let e = bowed(&format!("(pulse \"{steps}\" {tune})")).unwrap_err();
        assert!(e.contains("leans on a note that rings"), "{steps}: {e}");
    }
    // No edit of the steps leaves one so.
    for edit in [
        "'turn 1", "'turn 3", "'turn 5", "'back 0", "'add 2", "'drop 1", "'drop 3",
    ] {
        for steps in ["x---~---~---~---", "--x-~---x---~---", "x-.x~~-.|o---~---"] {
            let line = format!("(pulse (restruck {edit} \"{steps}\") {long})");
            bowed(&line).unwrap_or_else(|e| panic!("{edit} {steps}: {e}"));
        }
    }
}

/// And it is heard: neither the long note by itself nor as many bows.
#[test]
fn a_cello_leans_within_its_bow() {
    let play = |steps: &str| {
        let line = format!("(section 2 full (lead (pulse \"{steps}\" (tune (1 8)))))");
        measure::render(&of("(lead cello)", "", &line).unwrap().score, 0.5).unwrap()
    };
    let (long, leant, bows) = (
        play("x-------------------------------"),
        play("x-------~-------~-------~-------"),
        play("x-------x-------x-------x-------"),
    );
    let apart = |a: &[f32], b: &[f32]| {
        let off: Vec<f32> = a.iter().zip(b).map(|(a, b)| a - b).collect();
        loud(&off) / loud(b)
    };
    let (a, b) = (apart(&leant, &long), apart(&leant, &bows));
    println!("leaned against held {a:.2}, against bowed anew {b:.2}");
    assert!(a > 0.05 && b > 0.05, "{a:.3} {b:.3}");
}

/// What a note says of itself moves over all of it, however often it is struck
/// meanwhile: each stroke begins where the note has got to, and none anew.
#[test]
fn a_mark_goes_on_under_a_pulse() {
    let of = |line: &str| {
        let line = format!("(section 1 full (lead {line}))");
        at(
            &of("(lead cello)", "", &line).unwrap(),
            "vibrato",
            &[0.5, 1.5, 2.5, 3.5],
        )
    };
    let long = "(tune (1 4 (vibrato (0 2))))";
    let want = [0.25, 0.75, 1.25, 1.75];
    assert!(near(&of(long), &want), "held: {:?}", of(long));
    for steps in [
        "x---x---x---x---",
        "x-x-x-x-",
        "x---~---~---~---",
        "================",
    ] {
        let got = of(&format!("(pulse \"{steps}\" {long})"));
        assert!(near(&got, &want), "{steps}: {got:?}");
    }
    // (As if each stroke had said it by itself: that is another line.)
    let anew = of(
        "(tune (1 1 (vibrato (0 0.5))) (1 1 (vibrato (0 0.5))) (1 1 (vibrato (0 0.5))) (1 1 (vibrato (0 0.5))))",
    );
    assert!(!near(&anew, &want), "{anew:?}");
}

/// A gesture over a line is no note of it: nobody leans on one, and a lean cuts
/// none. Where a dot ends it, it has got as far as it would have by then.
#[test]
fn a_gesture_under_a_pulse_is_cut_and_never_leaned_on() {
    let of = |line: &str| {
        let line = format!("(section 2 full (lead {line}))");
        of("(lead cello)", "", &line)
    };
    let rest = "(shaped vibrato (shape 1) (tune (- 1) (1 7)))";
    let refused = of(&format!(
        "(pulse \"=---~---------------------------\" {rest})"
    ));
    let Err(why) = refused else {
        panic!("it leans on a rest");
    };
    assert!(why.contains("leans on a note that rings"), "{why}");
    let ramp = "(shaped (vibrato 4) (shape (0 2)) (tune (1 4)))";
    for (steps, beats, want) in [
        (
            "=---~---~---~---",
            &[0.5, 1.5, 2.5, 3.5][..],
            &[0.25, 0.75, 1.25, 1.75][..],
        ),
        ("=-------.-------", &[0.5, 1.5], &[0.25, 0.75]),
    ] {
        let p = of(&format!("(pulse \"{steps}\" {ramp})")).unwrap();
        let got = at(&p, "vibrato", beats);
        assert!(near(&got, want), "{steps}: {got:?}");
    }
}
