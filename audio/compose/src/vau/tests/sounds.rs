//! Whoever is hired has a sound of their own, and no two songs side by side the
//! same.

use super::super::books::{shelf, write_as};
use super::super::play::{Instrument, instrument};
use super::super::read::{page, read};
use super::super::sounds::{Song, dressed};
use super::super::turned::knobs;
use super::super::{piece_of, song};
use crate::pattern::lower::RATE;
use crate::pattern::measure::render;
use crate::pattern::time::Q;
use crate::pattern::tower::genre::Sound;
use std::collections::BTreeSet;
use synth::instruments::Kind;
use synth::instruments::node::sounds::{Draw, all};

/// Every row is an instrument a page can hire, every word one it turns, and no
/// range goes further than the word does; and a word stands in one entry.
#[test]
fn what_is_drawn_is_there_to_be_turned() {
    let mut wrong = Vec::new();
    let mut rows = BTreeSet::new();
    for (row, draws) in all() {
        if !rows.insert(row) {
            wrong.push(format!("{row} stands twice"));
        }
        let Some((i, _)) = instrument(&row.replace(' ', "-")) else {
            wrong.push(format!("{row} is no instrument"));
            continue;
        };
        let mut said = BTreeSet::new();
        for draw in *draws {
            let lines = match draw {
                Draw::Word(w, from, to) => vec![(*w, *from, *to)],
                Draw::Of(all) => all.iter().flat_map(|c| c.1).copied().collect(),
            };
            let words: BTreeSet<&str> = lines.iter().map(|l| l.0).collect();
            for w in words {
                if !said.insert(w) {
                    wrong.push(format!("{row}: `{w}` stands in two entries"));
                }
            }
            for (w, from, to) in lines {
                match knobs(i).iter().find(|k| k.word == w) {
                    Some(k) if [from, to].iter().all(|x| (k.least..=k.hi).contains(x)) => {}
                    Some(k) => wrong.push(format!(
                        "{row}: {w} from {from} to {to}, and it goes from {} to {}",
                        k.least, k.hi
                    )),
                    None => wrong.push(format!("{row} has no `{w}`")),
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What a page says of one player's `word`, in the phrase that is their sound.
fn of(page: &str, who: &str, word: &str) -> Vec<f64> {
    let named = format!("{who}-sound");
    let trees = read("page", page).unwrap();
    let sounds = (trees.iter().filter(|n| n.head() == Some("phrase")))
        .filter(|n| n.list().unwrap()[1].word() == Some(&*named));
    (sounds.flat_map(|n| n.list().unwrap()[2].list().unwrap()))
        .filter(|s| s.head() == Some(word))
        .map(|s| s.list().unwrap()[1].to_string().parse().unwrap())
        .collect()
}

#[test]
fn songs_side_by_side_have_other_sounds_and_a_song_its_own() {
    let pages: Vec<String> = (0..16)
        .map(|n| write_as("dubstep", "brostep", n).unwrap())
        .collect();
    assert_eq!(pages[3], write_as("dubstep", "brostep", 3).unwrap());
    for (word, long) in [("drive", 11.0), ("fold", 0.45), ("throat", 0.7)] {
        let all: Vec<f64> = pages.iter().map(|p| of(p, "growl", word)[0]).collect();
        for (n, w) in all.windows(2).enumerate() {
            // (Dealt round a ring: one end of a range lies beside the other.)
            let off = (w[1] - w[0]).abs() / long;
            assert!(
                off.min(1.0 - off) > 0.1,
                "{n}: {word} {} then {}",
                w[0],
                w[1]
            );
        }
    }
}

#[test]
fn a_page_keeps_what_it_says_itself() {
    let text = "(phrase drop (section 1 full (growl (hold 1))))
        (song t (players (growl smooth-growl (level 3) (drive 3) (fold 0.1 0.2) (then full))
                         (tape kit (tape 90 0.2)) (lead yoi))
          drop (section 1 open (growl (hold 1))) drop drop)";
    let mut folds = BTreeSet::new();
    for number in 0..40 {
        let song = Song { book: 7, number };
        let made = page(&dressed(&read("t", text).unwrap(), song).unwrap());
        assert_eq!(of(&made, "growl", "drive"), [3.0], "{made}");
        let fold = of(&made, "growl", "fold")[0];
        assert!((0.1..=0.2).contains(&fold), "{made}");
        folds.insert((100.0 * fold) as i64);
        assert_eq!(of(&made, "growl", "throat").len(), 1, "{made}");
        // The second drop has another, the third the first again.
        let lines: Vec<&str> = made.split("(rewrite growl-sound").collect();
        assert_eq!(lines.len(), 3, "{made}");
        let (second, third) = (lines[1], lines[2].trim_start());
        assert!(
            second.contains("(set fold") && second.contains("(set throat"),
            "{made}"
        );
        assert!(!second.contains("drive"), "{made}");
        assert!(third.starts_with("as-written"), "{made}");
        for kept in [
            "(growl growl-sound (level 3))",
            "(tape kit (tape 90 0.2))",
            "(lead yoi)",
        ] {
            assert!(made.contains(kept), "{kept}: {made}");
        }
    }
    assert!(folds.len() > 5, "{folds:?}");
}

/// Where `fold` is in the middle of each of these bars.
fn fold_in(page: &str, bars: i64) -> Vec<f32> {
    let p = piece_of("test", 0, page.to_owned()).unwrap_or_else(|e| panic!("{e}\n{page}"));
    let mut turned = p.score.turned(0).into_iter();
    let line = turned.find(|t| t.word == "fold").unwrap();
    (0..bars)
        .map(|b| {
            line.at(Q::bars(2 * b + 1).over(Q::bars(2)).unwrap())
                .unwrap()
        })
        .collect()
}

#[test]
fn a_sound_is_a_phrase_and_is_rewritten_like_one() {
    let bar = "(section 1 full (growl (tune (d2 4))))";
    let with = |lines: &str| {
        format!(
            "(use \"rewriting\") (phrase yoi (smooth-growl (drive 2) (fold 0.1)))
             (phrase other (deep-bass (drive 1)))
             (op torn (m) here (set drive 6 (nudge fold 0.3 m)))
             (song t (bpm 120) (key d minor) (players (growl yoi (level 2))) {lines})"
        )
    };
    let is = |lines: &str, want: &[f32]| {
        let got = fold_in(&with(lines), want.len() as i64);
        let near = got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-3);
        assert!(near, "{lines}: {got:?}");
    };
    is(
        &format!(
            "{bar} (rewrite yoi (set fold 0.4)) {bar} (rewrite yoi (nudge fold -0.2)) {bar}
             (rewrite yoi as-written) {bar} (rewrite yoi as-written torn) {bar}"
        ),
        &[0.1, 0.4, 0.2, 0.1, 0.4],
    );
    // At a bar of a scene; and a gesture goes before the sound.
    is(
        "(section 4 full (at 2 (rewrite yoi (set fold 0.3)))
          (growl (seq (tune (d2 8)) (shaped (fold 4) (shape 0.5) (tune (d2 4))) (tune (d2 4)))))",
        &[0.1, 0.3, 0.5, 0.3],
    );
    // An edit goes as far as there is, and no further.
    is(
        &format!("{bar} (rewrite yoi (nudge fold 7)) {bar}"),
        &[0.1, 1.0],
    );
    let then = |edit: &str| with(&format!("{bar} (rewrite yoi {edit}) {bar}"));
    for (page, why) in [
        (then("(set nonsense 1)"), "has no (nonsense 1)"),
        (then("(nudge nonsense 1)"), "has no `nonsense`"),
        (then("(back-to other)"), "stays on its instrument"),
        (with(bar).replace("(fold 0.1)", "(fold 3)"), "goes from"),
        (
            with(bar).replace("(fold 0.1)", "(level 3)"),
            "has no (level 3)",
        ),
        (
            with(bar).replace("yoi", "grand"),
            "an instrument and a phrase",
        ),
    ] {
        let said = song("t", &page, shelf).map(|_| ()).unwrap_err().to_string();
        assert!(said.contains(why), "{why}: {said}\n{page}");
    }
}

/// However few a row has, no two songs side by side have the same one, and all
/// of them come round.
#[test]
fn songs_side_by_side_have_other_kinds() {
    use crate::vau::chance::one_of;
    for of in 2..12 {
        for which in 0..40u64 {
            let which = seed::mix(which, 0x50);
            let all: Vec<usize> = (0..200).map(|n| one_of(which, n, of)).collect();
            assert!(all.windows(2).all(|w| w[0] != w[1]), "{of}: {all:?}");
            assert_eq!(all.iter().collect::<BTreeSet<_>>().len(), of);
        }
    }
}

/// How much of a sound is in each of 24 bands as wide as an ear hears them (dB
/// under the whole); what is further down than `floor` is not there.
fn ear(audio: &[f32], floor: f64) -> Vec<f64> {
    let hz = |i: usize| {
        let erb = (1.4253 + 37.8742 * i as f64 / 24.0) / 21.4;
        ((10f64.powf(erb) - 1.0) / 0.004_37) as f32
    };
    let bands: Vec<(f32, f32)> = (0..24).map(|i| (hz(i), hz(i + 1))).collect();
    let mono: Vec<f32> = audio.chunks(2).map(|c| c.iter().sum()).collect();
    let power = dsp::measure::band_power(&mono, RATE as f32, 4_096, 2_048, &bands);
    let all: f64 = power.iter().map(|p| f64::from(*p)).sum();
    assert!(all > 1e-9, "silent");
    let db = |p: &f32| (10.0 * (f64::from(*p) / all).max(1e-20).log10()).max(-floor);
    power.iter().map(db).collect()
}

/// How far each of these is from the one after it (dB).
fn apart(sounds: &[Vec<f32>], floor: f64) -> Vec<f64> {
    let ears: Vec<Vec<f64>> = sounds.iter().map(|a| ear(a, floor)).collect();
    let far = |a: &[f64], b: &[f64]| {
        let all: f64 = a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum();
        (all / a.len() as f64).sqrt()
    };
    ears.windows(2).map(|w| far(&w[0], &w[1])).collect()
}

/// A bar of the same riff by this instrument as each of these songs has it, and
/// nothing else of theirs: no level, no room.
fn riffs(word: &str, chair: Kind, numbers: impl Iterator<Item = u64>) -> Vec<Vec<f32>> {
    let line = match (instrument(word).unwrap().0, chair) {
        (Instrument::Sound(Sound::Wub(_) | Sound::Formant(..)), _) => {
            "(wobbled (rates 4) (low (low (tune (1 1) (1 1) (5 1) (4 1)))))"
        }
        (Instrument::Gabber(_), _) => "(grid (kick \"X---X---X---X---\"))",
        (_, Kind::Bass) => "(low (low (tune (1 1) (5 1/2) (4 1/2) (1 1) (3 1))))",
        (_, Kind::Drums) => {
            "(grid (kick \"X-------X-------\") (snare \"----X-------X---\") (hats \"x-x-x-x-x-x-x-x-\"))"
        }
        (_, Kind::Pad | Kind::Chords) => "(low (chords (1 2) (5 2)))",
        (_, Kind::Lead | Kind::Colour) => "(tune (1 1) (3 1/2) (5 1/2) (8 1) (5 1))",
    };
    let text = format!(
        "(song t (bpm 120) (key d minor) (players (v {word})) (section 1 full (v {line})))"
    );
    let trees = read("t", &text).unwrap();
    let sung = |number| {
        let book = seed::from_text("dubstep");
        let page = page(&dressed(&trees, Song { book, number }).unwrap());
        let p = piece_of("test", number, page).unwrap_or_else(|e| panic!("{word}: {e}"));
        render(&p.score, 0.0).unwrap()
    };
    numbers.map(sung).collect()
}

/// The owner's own question: eight songs in a row, and does each have another
/// sound? Every row that says what is drawn of it is asked, one riff at the same
/// loudness: no two neighbours nearer than 1.5 dB, and 3 dB apart in the mean.
#[test]
fn eight_songs_in_a_row_have_eight_sounds() {
    let near = |far: &[f64]| {
        let least = far.iter().copied().fold(f64::INFINITY, f64::min);
        (least, far.iter().sum::<f64>() / far.len() as f64)
    };
    let mut wrong = Vec::new();
    for (row, draws) in all() {
        let word = row.replace(' ', "-");
        let Some((_, chair)) = instrument(&word).filter(|_| !draws.is_empty()) else {
            continue;
        };
        let sounds = riffs(&word, chair, 93_040..93_048);
        let ((least, mean), (l, m)) = (near(&apart(&sounds, 50.0)), near(&apart(&sounds, 80.0)));
        let said = format!(
            "{row}: {mean:.1} dB apart, the nearest two {least:.1} (down to -80 dB: {m:.1}, {l:.1})"
        );
        println!("{said}");
        if least < 1.5 || mean < 3.0 {
            wrong.push(said);
        }
    }
    // (One song eight times has one.)
    let one = riffs("smooth-growl", Kind::Bass, std::iter::repeat_n(93_040, 3));
    assert!(near(&apart(&one, 50.0)).1 < 0.01, "a song is not itself");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Every word of a growl reaches what is heard: what it changes is no further
/// than 20 dB under the growl itself.
#[test]
fn a_growl_is_as_it_is_set() {
    let sung = |settings: &str| {
        let page = format!(
            "(song t (bpm 120) (key d minor) (players (growl smooth-growl {settings}))
             (section 2 full (growl (tune (d2 8)))))"
        );
        render(&piece_of("test", 0, page).unwrap().score, 0.0).unwrap()
    };
    let own = sung("");
    let changes = |settings: &str| {
        let power = |x: f32| f64::from(x).powi(2);
        let set = sung(settings);
        let off: f64 = own.iter().zip(&set).map(|(a, b)| power(a - b)).sum();
        10.0 * (off / own.iter().map(|x| power(*x)).sum::<f64>()).log10()
    };
    for word in ["(drive 6)", "(drive -5)", "(fold 0.45)", "(throat 0.7)"] {
        let by = changes(word);
        println!("{word}: {by:.1} dB");
        assert!(by > -20.0, "{word}: {by:.1} dB");
    }
    assert!(
        changes("(level 0)") < -60.0,
        "nothing said, and it is another"
    );
}
