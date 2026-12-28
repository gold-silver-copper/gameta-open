//! Whoever is hired has a sound of their own, and no two songs side by side the
//! same.

use super::super::books::{shelf, write_as};
use super::super::music::What;
use super::super::play::{Instrument, instrument, score};
use super::super::read::{Node, page, read};
use super::super::sounds::{Song, dressed, kinds as kinds_of};
use super::super::turned::knobs;
use super::super::{piece_of, song};
use crate::pattern::form::Line as Curve;
use crate::pattern::lower::{RATE, lower_unrecorded};
use crate::pattern::measure::render;
use crate::pattern::score::{Part, Strip};
use crate::pattern::time::Q;
use crate::pattern::tower::genre::{OWN, Sound};
use dsp::wobble::Patch;
use std::collections::{BTreeMap, BTreeSet};
use synth::fx::desk::Bus;
use synth::instruments::Kind;
use synth::instruments::node::sounds::{Draw, Line, all};
use synth::instruments::node::wobble::WobblePreset;
use synth::song::Role;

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
        let Some((i, _)) = instrument(row) else {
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
                    // (Of a few things one is one of them, and nothing between two.)
                    Some(k)
                        if k.roles.contains(&Role::Choice)
                            && (from != to || from.fract() != 0.0) =>
                    {
                        wrong.push(format!(
                            "{row}: {w} from {from} to {to}, and it is a choice"
                        ));
                    }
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
    let named = format!("sound-of-{who}");
    let trees = read("page", page).unwrap();
    let sounds = (trees.iter().filter(|n| n.head() == Some("phrase")))
        .filter(|n| n.list().unwrap()[1].word() == Some(&*named));
    (sounds.flat_map(|n| n.list().unwrap()[2].list().unwrap()))
        .filter(|s| s.head() == Some(word))
        .map(|s| s.list().unwrap()[1].to_string().parse().unwrap())
        .collect()
}

#[test]
fn songs_near_each_other_have_other_sounds_and_a_song_its_own() {
    let pages: Vec<String> = (0..16)
        .map(|n| write_as("dubstep", "brostep", n).unwrap())
        .collect();
    assert_eq!(pages[3], write_as("dubstep", "brostep", 3).unwrap());
    let sound = |p: &String| {
        let from = p.find("(phrase sound-of-growl").unwrap();
        p[from..].split("\n(").next().unwrap().to_owned()
    };
    let sounds: BTreeSet<String> = pages.iter().map(sound).collect();
    assert_eq!(sounds.len(), pages.len(), "{sounds:#?}");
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
        assert_eq!(of(&made, "growl", "spread").len(), 1, "{made}");
        // The second drop has another, the third the first again.
        let lines: Vec<&str> = made.split("(rewrite sound-of-growl").collect();
        assert_eq!(lines.len(), 3, "{made}");
        let (second, third) = (lines[1], lines[2].trim_start());
        assert!(
            second.contains("(set fold") && second.contains("(set spread"),
            "{made}"
        );
        assert!(!second.contains("drive"), "{made}");
        assert!(third.starts_with("as-written"), "{made}");
        for kept in [
            "(growl sound-of-growl (level 3))",
            "(tape sound-of-tape (tape 90 0.2))",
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
            with(bar).replace("(fold 0.1)", "(feet 3)"),
            "has no (feet 3)",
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

/// What moves can be rewritten as what stands still can: it goes on moving, so much
/// further or so many times itself, and a rule may say so again and again.
#[test]
fn what_moves_can_be_rewritten() {
    let page = |first: &str, edits: &str| {
        format!(
            "(use \"rewriting\") (phrase yoi (smooth-growl {first}))
             (phrase bar (section 1 full 0.8 (growl (tune (d2 1) (d2 3))) (drums (grid (kick \"X-------X-------\"))) (lead (tune (1 2) (- 2)))))
             (song t (bpm 120) (key d minor) (players (growl yoi) (drums tr808) (lead cello)) bar {edits} bar)"
        )
    };
    // (The second bar, an eighth at a time.)
    let second = |page: &str| -> Vec<f32> {
        let p = piece_of("test", 0, page.to_owned()).unwrap_or_else(|e| panic!("{e}\n{page}"));
        let turned = (0..p.score.parts().len()).flat_map(|k| p.score.turned(k));
        let line = turned.into_iter().find(|t| t.word == "fold").unwrap();
        let at = |k: i64| Q::bars(17 + 2 * k).over(Q::bars(16)).unwrap();
        (0..8).map(|k| line.at(at(k)).unwrap()).collect()
    };
    let near = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 2e-3);
    for way in [
        "(ramp 1 0 0.4)",
        "(ramp whole 0.1 0.4)",
        "(shape 0.1 (0.2 0.4))",
        "(ripple 1/3 0.1 0.4)",
        "(hit-by kick 0.1 0.4)",
        "(hit-by kick 0.1 0.4 1)",
        "(swell-to kick 0.1 0.4)",
        "(swell-to kick 0.1 0.4 1)",
        "(while lead 0.1 0.4)",
        "(while lead 0.4)",
        "(+ (while lead 0 0.2) (hit-by kick 0 0.2))",
        "(* 1/2 (ripple 1 0 0.8))",
        "(+ 0.1 (* 1/3 (ripple 1 0 0.8)))",
    ] {
        let is = |edits: &str, by: f32, times: f32| {
            let own = second(&page(
                "(fold 0)",
                &format!("(rewrite yoi (set fold '{way}))"),
            ));
            assert!(own.iter().any(|x| *x != own[0]), "{way}: {own:?}");
            let want: Vec<f32> = own.iter().map(|x| times * x + by).collect();
            let got = second(&page(&format!("(fold {way})"), edits));
            assert!(near(&got, &want), "{way} {edits}: {got:?}, not {want:?}");
        };
        is(&format!("(rewrite yoi (set fold {way}))"), 0.0, 1.0);
        is("(rewrite yoi (nudge fold 0.1))", 0.1, 1.0);
        is("(rewrite yoi (nudge fold 0.1) (nudge fold 0.2))", 0.3, 1.0);
        is(
            "(rewrite yoi (times fold 1/2) (times fold 3/5) (nudge fold -0.1))",
            -0.1,
            0.3,
        );
    }
    // Past its end it stops there, as a number does.
    let far = second(&page(
        "(fold (while lead 0.1 0.5))",
        "(rewrite yoi (nudge fold 0.7))",
    ));
    assert!(
        near(&far, &[0.8, 0.8, 0.8, 0.8, 1.0, 1.0, 1.0, 1.0]),
        "{far:?}"
    );
    // What piles up is one number, and is said so on the page.
    let said = piece_of(
        "test",
        0,
        page(
            "(fold (while lead 0.1 0.5))",
            "(rewrite yoi (nudge fold 0.1)) bar (rewrite yoi (nudge fold 0.1))",
        ),
    )
    .unwrap();
    let last = said.versions.iter().rfind(|v| v.phrase == "yoi").unwrap();
    assert!(
        last.text.contains("(+ 0.2 (while lead 0.1 1/2))"),
        "{}",
        last.text
    );
}

/// Two songs of a style are heard with a few numbers between them. However few
/// kinds a row has, side by side they differ; of six and more, up to four songs
/// apart always and five apart nearly always; all of them come round; and two
/// chairs of six do not always meet in the same pairs.
#[test]
fn songs_near_each_other_have_other_kinds() {
    use crate::vau::chance::one_of;
    let which = |k: u64| seed::mix(k, 0x50);
    for of in 2..15 {
        let mut five = 0;
        for k in 0..40 {
            let all: Vec<usize> = (93_000..93_200).map(|n| one_of(which(k), n, of)).collect();
            let same = |gap: usize| all.iter().zip(&all[gap..]).filter(|(a, b)| a == b).count();
            assert_eq!(same(1), 0, "{of}: {all:?}");
            assert_eq!(all.iter().collect::<BTreeSet<_>>().len(), of);
            if of >= 6 {
                assert_eq!([same(2), same(3), same(4)], [0; 3], "{of}: {all:?}");
                five += same(5);
            }
        }
        assert!(five < 40 * 200 / 10, "{of}: {five}");
    }
    let bands = |k: u64| {
        let pairs = (0..600).map(|n| (one_of(which(0), n, 6), one_of(which(k), n, 6)));
        pairs.collect::<BTreeSet<_>>().len()
    };
    let all: Vec<usize> = (1..21).map(bands).collect();
    assert!(
        all.iter().sum::<usize>() >= 12 * all.len(),
        "pairs of thirty-six: {all:?}"
    );
}

/// All settings of a row together are never near where they were a few songs ago.
#[test]
fn settings_do_not_come_back_soon() {
    use crate::vau::chance::along;
    for of in 1..7 {
        for number in 93_000..93_200 {
            let at = |n: u64| (0..of).map(move |k| along(7 + k as u64, n, (k, of)));
            for gap in 1..6 {
                let off = |(a, b): (f64, f64)| (a - b).abs().min(1.0 - (a - b).abs()).powi(2);
                let all: f64 = at(number).zip(at(number + gap)).map(off).sum();
                let far = (all / of as f64).sqrt();
                assert!(
                    far > if of == 1 { 0.08 } else { 0.18 },
                    "{of} settings, {gap} apart: {far:.2}"
                );
            }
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

/// How far two are from each other (dB).
fn between(a: &[f64], b: &[f64]) -> f64 {
    let all: f64 = a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum();
    (all / a.len() as f64).sqrt()
}

/// How far each of these is from the one `gap` after it (dB).
fn apart(sounds: &[Vec<f32>], gap: usize, floor: f64) -> Vec<f64> {
    let ears: Vec<Vec<f64>> = sounds.iter().map(|a| ear(a, floor)).collect();
    let pairs = ears.iter().zip(&ears[gap..]);
    pairs.map(|(a, b)| between(a, b)).collect()
}

/// A page with a bar of the same riff by this instrument, `set` so, and nothing
/// else: no level, no room.
fn riff(word: &str, chair: Kind, set: &str) -> String {
    let line = match (instrument(word).unwrap().0, chair) {
        (Instrument::Sound(Sound::Wub(_) | Sound::Formant(..)), _) => {
            "(wobbled (rates 4) (low (low (tune (1 1) (1 1) (5 1) (4 1)))))"
        }
        (Instrument::Noise(_), _) => "(rise 1)",
        (Instrument::Gabber(_), _) => "(low (low (tune (1 1) (1 1) (1 1) (1 1))))",
        (_, Kind::Bass) => "(low (low (tune (1 1) (5 1/2) (4 1/2) (1 1) (3 1))))",
        (_, Kind::Drums) if word == "low-clap" => {
            "(grid (clap \"----X-------X---\") (snare \"----X-------X---\"))"
        }
        (_, Kind::Drums) if word == "dull-hat" => "(grid (hats \"x-x-x-x-x-x-x-x-\"))",
        (_, Kind::Drums) => {
            "(grid (kick \"X-------X-------\") (snare \"----X-------X---\") (hats \"x-x-x-x-x-x-x-x-\"))"
        }
        (_, Kind::Pad | Kind::Chords) => "(low (chords (1 2) (5 2)))",
        (_, Kind::Lead | Kind::Colour) => "(tune (1 1) (3 1/2) (5 1/2) (8 1) (5 1))",
    };
    format!(
        "(song t (bpm 120) (key d minor) (players (v {word}{set})) (section 1 full (v {line})))"
    )
}

/// That bar as it is heard.
fn heard(word: &str, number: u64, page: String) -> Vec<f32> {
    let p = piece_of("test", number, page).unwrap_or_else(|e| panic!("{word}: {e}"));
    render(&p.score, 0.0).unwrap()
}

/// That bar as each of these songs has it.
fn riffs(word: &str, chair: Kind, numbers: impl Iterator<Item = u64>) -> Vec<Vec<f32>> {
    let trees = read("t", &riff(word, chair, "")).unwrap();
    let sung = |number| {
        let book = seed::from_text("dubstep");
        heard(
            word,
            number,
            page(&dressed(&trees, Song { book, number }).unwrap()),
        )
    };
    numbers.map(sung).collect()
}

/// Rows with fewer selves than six, whatever is done. How they are dealt cannot
/// keep songs near each other apart: of these every two kinds are to differ, and no
/// style hires one with nobody else for its chair. (None is added here but by the
/// lead.)
const FEW: [&str; 4] = ["gaida", "tuba", "oboe", "balafon"];

/// Rows whose kinds are bounded by the listener's ear: further apart they are mud
/// or squeak. How far (dB) they are in the mean, and only that, is less than the
/// others' 3. (None is added here but by the lead.)
const BOUNDED: [(&str, f64); 2] = [("scooped", 2.85), ("sludge", 2.65)];

/// The most kinds something drawn of a row has.
fn kinds(draws: &[Draw]) -> usize {
    let of = |d: &Draw| match d {
        Draw::Of(all) => all.len(),
        Draw::Word(..) => 0,
    };
    draws.iter().map(of).max().unwrap_or(0)
}

/// The two kinds of a row that lie nearest, and how near (dB), each halfway along.
fn nearest_kinds(word: &str, chair: Kind, draws: &[Draw]) -> (f64, String) {
    let mut near = (f64::INFINITY, String::new());
    for draw in draws {
        let Draw::Of(all) = draw else { continue };
        let ears: Vec<Vec<f64>> = (all.iter())
            .map(|(_, line)| {
                let set: String = (line.iter())
                    .map(|(w, from, to)| format!(" ({w} {:.3})", 0.5 * (from + to)))
                    .collect();
                ear(&heard(word, 0, riff(word, chair, &set)), 50.0)
            })
            .collect();
        for (k, a) in ears.iter().enumerate() {
            for (n, b) in ears.iter().enumerate().skip(k + 1) {
                let far = between(a, b);
                if far < near.0 {
                    near = (far, format!("{} and {}", all[k].0, all[n].0));
                }
            }
        }
    }
    near
}

/// What is wrong with calling these `few`: one that has six kinds as others have,
/// and one that a style hires with nobody else for its chair.
fn not_few(few: &[&str], styles: &[(String, String)]) -> Vec<String> {
    let mut wrong = Vec::new();
    for row in few {
        match all().find(|r| r.0 == *row).map(|r| kinds(r.1)) {
            Some(1..6) => {}
            has => wrong.push(format!("{row} has {has:?} kinds")),
        }
    }
    fn words(n: &Node, out: &mut BTreeSet<String>) {
        let kind = |w: &&str| instrument(w).is_some();
        out.extend(n.word().filter(kind).map(str::to_owned));
        (n.list().unwrap_or_default().iter()).for_each(|x| words(x, out));
    }
    fn alone(n: &Node, few: &[&str], out: &mut Vec<String>) {
        let l = n.list().unwrap_or_default();
        let mut hired = BTreeSet::new();
        match n.head() {
            Some("hire") => words(n, &mut hired),
            Some("players") => {
                for p in l.iter().filter_map(Node::list) {
                    let named = p.get(1).and_then(Node::word);
                    out.extend(named.filter(|w| few.contains(w)).map(str::to_owned));
                }
            }
            _ => {}
        }
        if let (1, Some(one)) = (hired.len(), hired.first()) {
            out.extend(few.contains(&one.as_str()).then(|| one.clone()));
        }
        l.iter().for_each(|x| alone(x, few, out));
    }
    for (name, text) in styles {
        let mut out = Vec::new();
        (read(name, text).unwrap().iter()).for_each(|n| alone(n, few, &mut out));
        wrong.extend(
            out.iter()
                .map(|w| format!("{name}: {w} has its chair alone")),
        );
    }
    wrong
}

/// The list of the few is no way round the law: a row like any other is refused on
/// it, and so is one of them that a style has nobody else for.
#[test]
fn the_few_are_few_and_never_hired_alone() {
    let mut styles = Vec::new();
    let songs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("songs");
    super::shelf::all_songs(&songs, &mut styles);
    // (What is written by hand is as it is.)
    styles.retain(|s| !s.0.contains("/hand/") && !s.0.contains("/edits/"));
    assert!(styles.len() > 40, "only {} books read", styles.len());
    let wrong = not_few(&FEW[..], &styles);
    assert!(wrong.is_empty(), "{wrong:#?}");
    let page = |p: &str| [("planted".to_owned(), p.to_owned())];
    for (few, planted, why) in [
        (&["bell"][..], "", "bell has Some(6) kinds"),
        (&["no such row"][..], "", "no such row has None kinds"),
        (&FEW[..], "(let x (hire 'oboe))", "oboe has its chair alone"),
        (
            &FEW[..],
            "(let x (hire 'tuba 'tuba))",
            "tuba has its chair alone",
        ),
        (
            &FEW[..],
            "(players (lead gaida (level 2)))",
            "gaida has its chair alone",
        ),
    ] {
        let said = not_few(few, &page(planted));
        assert!(said.iter().any(|s| s.contains(why)), "{why}: {said:?}");
    }
    assert!(not_few(&FEW[..], &page("(let x (hire 'oboe 'flute))")).is_empty());
}

/// The owner's own question: eight songs in a row, and does each have another
/// sound? One style is heard with one to five numbers from song to song, so it is
/// asked at every such distance. Every row that says what is drawn of it is asked,
/// one riff at the same loudness: 3 dB apart in the mean, no two side by side
/// nearer than 1.5, and none that is heard next nearer than 1. Of the [`FEW`] it is
/// asked that no two of their kinds are nearer than 1.5, of the [`BOUNDED`] a mean of
/// their own.
#[test]
fn eight_songs_in_a_row_have_eight_sounds() {
    let least = |far: &[f64]| far.iter().copied().fold(f64::INFINITY, f64::min);
    let mut wrong = Vec::new();
    for (row, draws) in all() {
        if !["tuba", "horn", "trumpet", "trombone"].contains(row) {
            continue;
        }
        let word = (*row).to_owned();
        let Some((_, chair)) = instrument(&word).filter(|_| !draws.is_empty()) else {
            continue;
        };
        if FEW.contains(row) {
            let (near, which) = nearest_kinds(&word, chair, draws);
            let said = format!(
                "{row}: {} kinds, {near:.3} dB between {which}",
                kinds(draws)
            );
            println!("{said}");
            if true {
                wrong.push(said);
            }
            continue;
        }
        let sounds = riffs(&word, chair, 93_040..93_048);
        let each: Vec<Vec<f64>> = (1..6).map(|gap| apart(&sounds, gap, 50.0)).collect();
        let all = each.concat();
        let mean = all.iter().sum::<f64>() / all.len() as f64;
        let nearest: Vec<String> = each.iter().map(|e| format!("{:.3}", least(e))).collect();
        let said = format!(
            "{row}: {mean:.3} dB apart; the nearest at 1 to 5 songs {}; {} kinds",
            nearest.join(" "),
            kinds(draws)
        );
        println!("{said}");
        let bound = BOUNDED.iter().find(|b| b.0 == *row).map_or(3.0, |b| b.1);
        if true || mean < bound || least(&each[0]) < 1.5 || least(&all) < 1.0 {
            wrong.push(said);
        }
    }
    // (One song eight times has one.)
    let one = riffs("smooth-growl", Kind::Bass, std::iter::repeat_n(93_040, 3));
    assert!(
        apart(&one, 1, 50.0).iter().all(|d| *d < 0.01),
        "a song is not itself"
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// How much of a sound lies between 3 and 6.5 kHz (dB under the whole).
fn top(audio: &[f32]) -> f64 {
    let mono: Vec<f32> = audio.chunks(2).map(|c| c.iter().sum()).collect();
    let bands = [(20.0, 3_000.0), (3_000.0, 6_500.0), (6_500.0, 16_000.0)];
    let power = dsp::measure::band_power(&mono, RATE as f32, 4_096, 2_048, &bands);
    let all: f64 = power.iter().map(|p| f64::from(*p)).sum();
    assert!(all > 1e-9, "silent");
    10.0 * (f64::from(power[1]) / all).max(1e-12).log10()
}

/// The torn bass as it was when it had grown sharper than anything the owner had
/// heard: what the law under this one is there to find.
static TOO_SHARP: WobblePreset = WobblePreset {
    name: "torn bass",
    says: "sharper than today's growl",
    patch: Patch {
        blend: 0.5,
        detune: 34.0,
        unison: 40.0,
        feedback: 1.8,
        index: (2.6, 6.5),
        noise: 0.1,
        cutoff: (700.0, 6_500.0),
        resonance: 1.0,
        throat: 0.0,
        talk: 0.0,
        drive: 10.0,
        body: 0.0,
        after: (520.0, 4_600.0),
        after_q: 1.4,
        open: 0.5,
        sub: 1.1,
        floor: 220.0,
        level: 0.5,
        makeup: 3.63,
        ..Patch::WOBBLE
    },
};

/// Nothing a song can draw of a bass is brighter than the growl the owner knows, as
/// it is by itself: every kind of every bass a synth makes, at both ends of what is drawn of it.
/// (He has not said yet how sharp an edge may be.)
#[test]
fn no_bass_is_brighter_than_the_growl_he_knows() {
    let sung = |word: &str, settings: &str, other: Option<&'static WobblePreset>| {
        let page = riff(word, Kind::Bass, &format!(" {settings}"));
        let mut song = song("t", &page, shelf).unwrap_or_else(|e| panic!("{word}: {e}"));
        if let Some(preset) = other {
            song.players[0].instrument = Instrument::Sound(Sound::Formant(preset, &OWN));
        }
        top(&render(&score(&song).unwrap().0, 0.0).unwrap())
    };
    let most = sung("smooth-growl", "", None) + 1.0;
    let mut asked = Vec::new();
    for (row, draws) in all() {
        let word = (*row).to_owned();
        // (The basses a synth makes: a bass guitar's torn amp was heard, and is liked.)
        let made = |i| match i {
            Instrument::Sound(s) => {
                matches!(
                    s,
                    Sound::Wub(_)
                        | Sound::Formant(..)
                        | Sound::Eight(_)
                        | Sound::Tone(_)
                        | Sound::Acid
                        | Sound::Struck(_)
                )
            }
            _ => false,
        };
        if instrument(&word).is_none_or(|(i, chair)| chair != Kind::Bass || !made(i)) {
            continue;
        }
        let mut kinds: Vec<&(&str, Line)> = (draws.iter())
            .filter_map(|d| match d {
                Draw::Of(all) => Some(all.iter()),
                Draw::Word(..) => None,
            })
            .flatten()
            .collect();
        // (A row of settings and no kinds has one: itself.)
        if kinds.is_empty() {
            kinds.push(&("its own", &[]));
        }
        for (kind, line) in kinds {
            for (along, by_themselves) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                let end = |(w, a, b): &(&str, f32, f32), e: i32| {
                    format!("({w} {})", if e == 0 { a } else { b })
                };
                let mut said: Vec<String> = line.iter().map(|l| end(l, along)).collect();
                for draw in *draws {
                    if let Draw::Word(w, a, b) = draw {
                        said.push(end(&(*w, *a, *b), by_themselves));
                    }
                }
                asked.push((word.clone(), *kind, said.join(" ")));
            }
        }
    }
    assert!(asked.len() > 400, "{}", asked.len());
    let threads = std::thread::available_parallelism().map_or(2, usize::from);
    let share = asked.len().div_ceil(threads);
    let tops: Vec<f64> = std::thread::scope(|s| {
        let all: Vec<_> = (asked.chunks(share))
            .map(|some| {
                s.spawn(|| {
                    let of = |(word, _, said): &(String, &str, String)| sung(word, said, None);
                    some.iter().map(of).collect::<Vec<_>>()
                })
            })
            .collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    let mut highest: BTreeMap<String, f64> = BTreeMap::new();
    for ((word, kind, _), top) in asked.iter().zip(tops) {
        let of = highest.entry(format!("{word}, {kind}")).or_insert(top);
        *of = of.max(top);
    }
    for (what, top) in &highest {
        println!("{what}: {top:.1} dB of {most:.1}");
    }
    highest.retain(|_, top| *top > most);
    assert!(highest.is_empty(), "over {most:.1} dB: {highest:#.1?}");
    let sharp = sung(
        "torn-bass",
        "(bright 0.4) (rough 0.3) (spread 1)",
        Some(&TOO_SHARP),
    );
    assert!(
        sharp > most + 2.0,
        "the planted one is not found: {sharp:.1}"
    );
}

/// Rows with kinds that are not as loud as they are yet, each to be levelled in its
/// own instrument. This list only gets shorter: a row that is even is taken off it.
const UNEVEN: [&str; 12] = [
    "bassgtr",
    "boom-kick",
    "cello",
    "clean",
    "double-bass",
    "garage-kit",
    "hard-kick",
    "kanun",
    "kit",
    "punch-kick",
    "thall",
    "tight-kit",
];

/// How much louder or quieter than itself a kind may be (dB).
const AS_LOUD: f64 = 2.0;

/// Whatever is drawn of a row, the mix stands: each of its kinds, in the middle of
/// what is drawn of it, is as loud as the row by itself. (Gated, so that what dies
/// away sooner is not quieter for its silence; a pad on chords as long as a song's,
/// or what swells sooner would be the louder one.)
fn every_kind_is_as_loud_as_its_row(part: usize) {
    let loud = |word: &str, chair: Kind, set: &str| {
        let page = match chair {
            Kind::Pad => format!(
                "(song t (bpm 120) (key d minor) (players (v {word}{set}))
                 (section 4 full (v (low (chords (1 8) (5 8))))))"
            ),
            _ => riff(word, chair, set),
        };
        f64::from(dsp::measure::loudness(&heard(word, 0, page), RATE as f32))
    };
    let mut asked = Vec::new();
    for (row, draws) in all().skip(part).step_by(LOUD_PARTS) {
        let word = (*row).to_owned();
        let Some((_, chair)) = instrument(&word) else {
            continue;
        };
        let middle = |(w, a, b): &(&str, f32, f32)| format!(" ({w} {})", 0.5 * (a + b));
        let by_themselves: String = (draws.iter())
            .filter_map(|d| match d {
                Draw::Word(w, a, b) => Some(middle(&(*w, *a, *b))),
                Draw::Of(_) => None,
            })
            .collect();
        for draw in *draws {
            let Draw::Of(kinds) = draw else { continue };
            for (kind, line) in *kinds {
                let own: String = line.iter().map(middle).collect();
                asked.push((word.clone(), chair, *kind, own + &by_themselves));
            }
        }
    }
    let threads = std::thread::available_parallelism().map_or(2, usize::from);
    let share = asked.len().div_ceil(threads).max(1);
    let off: Vec<f64> = std::thread::scope(|s| {
        let all: Vec<_> = (asked.chunks(share))
            .map(|some| {
                s.spawn(move || {
                    let mut plain: BTreeMap<&str, f64> = BTreeMap::new();
                    let mut off = Vec::new();
                    for (word, chair, _, set) in some {
                        let own = *(plain.entry(word)).or_insert_with(|| loud(word, *chair, ""));
                        off.push(loud(word, *chair, set) - own);
                    }
                    off
                })
            })
            .collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    let mut wrong = Vec::new();
    let mut uneven: BTreeSet<&str> = BTreeSet::new();
    for ((word, _, kind, _), off) in asked.iter().zip(off) {
        // (To a tenth, as it is said: no kind stands on the edge by a hair, one
        // way on one machine and the other on the next.)
        let off = (10.0 * off).round() / 10.0;
        println!("LOUD {word}, {kind}: {off:+.1} dB");
        // (What is no number is no loudness: wrong too.)
        if off.is_nan() || off.abs() > AS_LOUD {
            uneven.insert(word);
            if !UNEVEN.contains(&word.as_str()) {
                wrong.push(format!("{word}, {kind}: {off:+.1} dB"));
            }
        }
    }
    let here: BTreeSet<&str> = asked.iter().map(|a| a.0.as_str()).collect();
    for row in here
        .iter()
        .filter(|r| UNEVEN.contains(r) && !uneven.contains(*r))
    {
        wrong.push(format!("{row} is even now: take it off the list"));
    }
    assert!(
        wrong.is_empty(),
        "{} of {}: {wrong:#?}",
        wrong.len(),
        asked.len()
    );
}

const LOUD_PARTS: usize = 4;

#[test]
fn every_kind_is_as_loud_as_its_row_0() {
    for row in UNEVEN {
        assert!(
            all().any(|r| r.0 == row),
            "{row} is no row, and stands as an uneven one"
        );
    }
    every_kind_is_as_loud_as_its_row(0);
}

#[test]
fn every_kind_is_as_loud_as_its_row_1() {
    every_kind_is_as_loud_as_its_row(1);
}

#[test]
fn every_kind_is_as_loud_as_its_row_2() {
    every_kind_is_as_loud_as_its_row(2);
}

#[test]
fn every_kind_is_as_loud_as_its_row_3() {
    every_kind_is_as_loud_as_its_row(3);
}

/// A bass that talks goes on talking when one of what its vowels move is set: the
/// two are added.
#[test]
fn a_setting_does_not_silence_the_vowels() {
    let sung = |settings: &str| {
        let page = format!(
            "(song t (bpm 120) (key d minor) (players (growl brostep-bass {settings}))
             (section 2 full (growl (tune (d2 8)))))"
        );
        render(&piece_of("test", 0, page).unwrap().score, 0.0).unwrap()
    };
    // (How far from bar to bar half a beat is from the one after it.)
    let moves = |audio: &[f32]| {
        let long = audio.len() / 32 * 2;
        let ears: Vec<Vec<f64>> = (audio.chunks_exact(long).take(14))
            .map(|a| ear(a, 50.0))
            .collect();
        let far =
            |w: &[Vec<f64>]| -> f64 { w[0].iter().zip(&w[1]).map(|(a, b)| (a - b).abs()).sum() };
        ears.windows(2).map(far).sum::<f64>() / 13.0 / 24.0
    };
    let (own, set) = (moves(&sung("")), moves(&sung("(fold 0.2) (throat 0.2)")));
    println!("from half beat to half beat {own:.1} dB, and {set:.1} as it is set");
    assert!(set > 0.6 * own, "{own:.1} dB, and {set:.1} when it is set");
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

/// Where a growl's `fold` is at each of these beats, set so, while somebody else
/// plays that.
fn folded(set: &str, others: &str, beats: &[f64]) -> Result<Vec<f32>, String> {
    let page = format!(
        "(phrase yoi (smooth-growl (fold {set})))
         (song t (bpm 120) (key d minor) (players (growl yoi) (drums tr808) (lead cello) (deck tape-deck))
           (section 2 full (growl (tune (d2 1) (d2 3) (d2 4))) {others}))"
    );
    let p = piece_of("test", 0, page)?;
    let turned = (0..p.score.parts().len()).flat_map(|k| p.score.turned(k));
    let line = turned.into_iter().find(|t| t.word == "fold").unwrap();
    let at = |b: &f64| Q::bars((b * 64.0) as i64).over(Q::bars(256)).unwrap();
    Ok(beats.iter().map(|b| line.at(at(b)).unwrap()).collect())
}

/// Each way of moving is where it says it is; and what cannot be is refused by
/// name.
#[test]
fn a_sound_moves_as_it_is_written() {
    let kick = "(drums (grid (kick \"X-------X-------\")))";
    let sung = "(lead (tune (1 2) (- 2) (1 4)))";
    let mut wrong = Vec::new();
    for (set, others, beats, want) in [
        (
            "(ramp whole 0 0.8)",
            "",
            &[0.0, 2.0, 4.0, 8.0][..],
            &[0.0, 0.2, 0.4, 0.8][..],
        ),
        (
            "(ramp 1 0 0.8)",
            "",
            &[0.0, 2.0, 4.0, 7.0][..],
            &[0.0, 0.4, 0.8, 0.8][..],
        ),
        (
            "(shape 0.1 (0.2 0.4))",
            "",
            &[0.5, 1.5, 2.5, 3.5],
            &[0.1, 0.3, 0.1, 0.3],
        ),
        (
            "(ripple 1/4 0.1 0.5)",
            "",
            &[0.0, 0.25, 0.5, 0.75, 1.0],
            &[0.1, 0.3, 0.5, 0.3, 0.1],
        ),
        (
            "(hit-by kick 0.1 0.5)",
            kick,
            &[0.0, 0.25, 0.5, 1.5, 2.0, 2.25],
            &[0.5, 0.3, 0.1, 0.1, 0.5, 0.3],
        ),
        (
            "(while lead 0.1 0.5)",
            sung,
            &[0.5, 1.5, 2.5, 3.5, 5.0],
            &[0.1, 0.1, 0.5, 0.5, 0.1],
        ),
        (
            "(+ 0.1 (ramp 1 0 0.8))",
            "",
            &[0.0, 2.0, 4.0],
            &[0.1, 0.5, 0.9],
        ),
        (
            "(* 1/2 (ripple 1/4 0 0.8))",
            "",
            &[0.0, 0.5, 1.0],
            &[0.0, 0.4, 0.0],
        ),
        (
            "(+ (while lead 0 0.2) (hit-by kick 0 0.4))",
            &format!("{kick} {sung}"),
            &[0.25, 2.25, 3.0],
            &[0.2, 0.4, 0.2],
        ),
    ] {
        match folded(set, others, beats) {
            Ok(got) if got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.02) => {}
            got => wrong.push(format!("{set}: {got:?}, not {want:?}")),
        }
    }
    // Each note its own, and one page the same again.
    let each = || {
        folded(
            "(each-note (/ (between 0 100) 100))",
            "",
            &[0.5, 1.5, 3.5, 5.0],
        )
        .unwrap()
    };
    let got = each();
    assert_eq!(got, each());
    assert!(
        got[1] == got[2] && got[0] != got[1] && got[1] != got[3],
        "{got:?}"
    );
    for (set, why) in [
        ("(ramp 1 0 3)", "goes from -1 to 1, not 3"),
        ("(+ 0.8 (ripple 1 0 0.5))", "not 1.3"),
        ("(ripple 1/256 0 1)", "is heard as steps"),
        ("(while nobody 0 1)", "nobody called `nobody` plays"),
        ("(/ (ripple 1 0 1) 2)", "should be a number"),
        ("(tune (1 4))", "should be a number and is music"),
    ] {
        match folded(set, "", &[0.0]) {
            Err(said) if said.contains(why) => {}
            got => wrong.push(format!("{set}: {got:?}, and not: {why}")),
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A page asks for a kind by its name, and has what makes it, whatever that is; all
/// else its sound says stays; and it is told which there are.
#[test]
fn a_sound_can_become_a_kind_of_its_instrument() {
    let row = all().find(|r| r.0 == "long-808").unwrap();
    let kinds = row.1.iter().find_map(|d| match d {
        Draw::Of(all) => Some(*all),
        Draw::Word(..) => None,
    });
    let made = |edit: &str| {
        let page = format!(
            "(phrase deep (long-808 (level -1) (drive 23)))
             (song t (bpm 120) (key d minor) (players (sub deep)) (section 1 full (sub (tune (d2 4))))
               (rewrite deep {edit}) (section 1 full (sub (tune (d2 4)))))"
        );
        piece_of("test", 0, page).map(|p| p.versions.last().unwrap().text.clone())
    };
    for &(name, line) in kinds.unwrap() {
        // (By its name alone, too.)
        for text in [made(&format!("(turned-into {name})")), made(name)] {
            let text = text.unwrap();
            assert!(text.contains("(level -1)"), "{text}");
            for (word, from, to) in line {
                let said: Vec<&str> = text.split(&format!("({word} ")).skip(1).collect();
                assert_eq!(said.len(), 1, "{name}, {word}: {text}");
                let to_: f32 = said[0].split(')').next().unwrap().parse().unwrap();
                let (a, b) = (from.min(*to) - 0.051, from.max(*to) + 0.051);
                assert!((a..=b).contains(&to_), "{name}, {word}: {text}");
            }
        }
    }
    let said = made("(turned-into nonsense)").unwrap_err();
    assert!(said.contains("has no kind `nonsense`: there are"), "{said}");
}

/// How loud the page has a player's sound and what a kind is trimmed by are two
/// things: whatever kind it becomes, the page's level is still there, and there is
/// one trim, the new kind's. (So a row trims all of its kinds or none.)
#[test]
fn a_kinds_trim_leaves_the_pages_level() {
    let mut asked = 0;
    for (row, draws) in all() {
        let kinds = draws.iter().flat_map(|d| match d {
            Draw::Of(all) => all.iter(),
            Draw::Word(..) => [].iter(),
        });
        let trim = |line: &[(&str, f32, f32)]| line.iter().find(|l| l.0 == "trim").map(|l| l.1);
        let kinds: Vec<_> = kinds.map(|k| (k.0, trim(k.1))).collect();
        if kinds.iter().all(|k| k.1.is_none()) {
            continue;
        }
        for (kind, trim) in kinds {
            let trim = trim.unwrap_or_else(|| panic!("{row}, {kind} has no trim"));
            let page = format!(
                "(phrase own ({row} (level -4) (trim 5.5)))
                 (song t (bpm 120) (key d minor) (players (v own)) (section 1 full (v (tune (1 4))))
                   (rewrite own (turned-into {kind})) (section 1 full (v (tune (1 4)))))"
            );
            let p = piece_of("test", 0, page).unwrap_or_else(|e| panic!("{row}, {kind}: {e}"));
            let text = &p.versions.last().unwrap().text;
            let said = |word: &str| -> Vec<f32> {
                let before = format!("({word} ");
                let all = text.split(&before).skip(1);
                all.map(|t| t.split(')').next().unwrap().parse().unwrap())
                    .collect()
            };
            assert_eq!(said("level"), [-4.0], "{row}, {kind}: {text}");
            let trims = said("trim");
            assert!(
                trims.len() == 1 && (trims[0] - trim).abs() < 0.01,
                "{row}, {kind}: {text}"
            );
            asked += 1;
        }
    }
    assert!(asked > 60, "{asked}");
}

/// Who is hit by something is hit as hard as it strikes, from a tape as from a
/// hand; and a soft stroke lets go of nothing that a hard one still holds.
#[test]
fn a_way_is_hit_as_hard_as_the_stroke() {
    let hand = "(drums (grid (kick \"X-------o-------\")))";
    let tape = "(deck (reel 120 0.2 (drums (grid (kick \"X-------o-------\")))))";
    let beats: &[f64] = &[0.0, 0.25, 1.0, 2.0, 2.25, 3.0];
    let want: &[f32] = &[0.5, 0.3, 0.1, 0.32, 0.21, 0.1];
    let near = |set: &str, others: &str, beats: &[f64], want: &[f32]| {
        let got = folded(set, others, beats).unwrap();
        let same = got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.02);
        assert!(same, "{set} {others}: {got:?}, not {want:?}");
    };
    near("(hit-by kick 0.1 0.5)", hand, beats, want);
    for who in ["kick", "drums", "deck"] {
        near(&format!("(hit-by {who} 0.1 0.5)"), tape, beats, want);
    }
    // (Three tenths are left of the hard one when the soft one, of 0.22, falls.)
    let close = "(drums (grid (kick \"X-o-------------\")))";
    near(
        "(hit-by kick 0.1 0.5 2)",
        close,
        &[0.0, 0.5, 1.5, 2.5],
        &[0.5, 0.4, 0.25, 0.1],
    );
    // A drum that is not on the tape hits nobody.
    near("(hit-by snare 0.1 0.5)", tape, beats, &[0.1; 6]);
}

/// A swell is over as they strike, and not before: it is as far as they strike hard,
/// it does not hurry to one that comes sooner than it is long, and after the last there
/// is none. From a tape as from a hand.
#[test]
fn a_swell_ends_with_the_stroke() {
    // (Strokes at the beats 2 and 2 1/2, and a soft one at 5.)
    let hits = "(kick \"--------X-X-----|----o-----------\")";
    let hand = format!("(drums (grid {hits}))");
    let tape = format!("(deck (reel 120 0.2 (drums (grid {hits}))))");
    let near = |set: &str, others: &str, beats: &[f64], want: &[f32]| {
        let got = folded(set, others, beats).unwrap_or_else(|e| panic!("{set} {others}: {e}"));
        let same = got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.03);
        assert!(same, "{set} {others}: {got:?}, not {want:?}");
    };
    let beats = &[0.5, 1.0, 1.5, 1.9, 2.1, 2.4, 2.6, 4.0, 4.75, 5.5];
    // (Of the second, half a beat after the first, it gets half of the way.)
    let want = &[0.1, 0.1, 0.3, 0.46, 0.14, 0.26, 0.1, 0.1, 0.265, 0.1];
    for (who, others) in [
        ("kick", &hand),
        ("drums", &hand),
        ("kick", &tape),
        ("deck", &tape),
    ] {
        near(&format!("(swell-to {who} 0.1 0.5 1)"), others, beats, want);
    }
    near(
        "(swell-to kick 0.1 0.5)",
        &hand,
        &[1.4, 1.75, 1.9, 2.25, 2.4],
        &[0.1, 0.3, 0.42, 0.3, 0.42],
    );
    let wrong = folded("(swell-to nobody 0.1 0.5)", &hand, &[0.0]).unwrap_err();
    assert!(wrong.contains("nobody called `nobody` plays"), "{wrong}");
}

/// What goes by whether somebody plays in a scene goes by nothing they do in it: it is
/// there as the scene begins, and `playing` says the same of every one.
#[test]
fn a_way_goes_by_who_plays_in_a_scene() {
    // (In two bars, two in which they enter late, one, two, one and one.)
    let page = |set: &str| {
        let hits = "(drums (loop (grid (kick \"X---------------\"))))";
        let scene = |bars: u32, role: &str, drums: &str| {
            format!(
                "(section {bars} {role} (growl (loop (tune (d2 4)))) {drums}
                   (lead (if (playing drums) (hold 1) (hold 5))))"
            )
        };
        let scenes = [
            scene(2, "open", ""),
            scene(2, "full", &format!("(enters 2 {hits})")),
            scene(1, "quiet", hits),
            scene(2, "quiet", ""),
            scene(1, "full", hits),
            scene(1, "close", ""),
        ];
        format!(
            "(phrase yoi (smooth-growl (fold {set})))
             (song t (bpm 120) (key d minor) (players (growl yoi) (drums tr808) (lead cello)) {})",
            scenes.join(" ")
        )
    };
    let at = |set: &str, bars: &[f64]| -> Vec<f32> {
        let p = piece_of("test", 0, page(set)).unwrap_or_else(|e| panic!("{set}: {e}"));
        let turned = (0..p.score.parts().len()).flat_map(|k| p.score.turned(k));
        let line = turned.into_iter().find(|t| t.word == "fold").unwrap();
        let bar = |b: &f64| Q::bars((b * 256.0) as i64).over(Q::bars(256)).unwrap();
        bars.iter().map(|b| line.at(bar(b)).unwrap()).collect()
    };
    let near = |set: &str, bars: &[f64], want: &[f32]| {
        let got = at(set, bars);
        let same = got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.02);
        assert!(same, "{set}: {got:?}, not {want:?}");
    };
    near(
        "(while (playing drums) 0.5 0.1)",
        &[0.5, 1.5, 2.1, 3.5, 4.5, 5.5, 6.5, 7.5, 8.5],
        &[0.1, 0.3, 0.5, 0.5, 0.3, 0.1, 0.3, 0.3, 0.1],
    );
    near(
        "(while (playing drums) 0.5 0.1 2)",
        &[1.4, 1.75, 2.1, 4.4, 4.75, 5.1],
        &[0.1, 0.3, 0.5, 0.5, 0.3, 0.1],
    );
    let song = song("t", &page("0"), shelf).unwrap();
    let sung = (song.music.events.iter()).filter(|e| e.part.as_deref() == Some("lead"));
    let sung: Vec<f32> = sung
        .filter_map(|e| match e.what {
            What::Note { pitch, .. } => Some(pitch),
            _ => None,
        })
        .collect();
    let (with, without) = (sung[1], sung[0]);
    assert!(with != without, "{sung:?}");
    assert_eq!(sung, [without, with, with, without, with, without]);
    for (set, why) in [
        (
            "(while (playing nobody) 0.5 0.1)",
            "nobody called `nobody` plays",
        ),
        (
            "(while drums 0.5 0.1 2)",
            "(while player sounding resting) or",
        ),
    ] {
        let said = piece_of("test", 0, page(set)).map(|_| ()).unwrap_err();
        assert!(said.contains(why), "{set}: {said}");
    }
}

/// With no second number it is as the player is by themselves, whoever says that: the
/// instrument, their line on the page, or nobody.
#[test]
fn what_is_left_out_is_the_players_own() {
    let (growl, _) = instrument("smooth-growl").unwrap();
    let own = knobs(growl)
        .iter()
        .find(|k| k.word == "fold")
        .unwrap()
        .default;
    let sung = "(lead (tune (1 2) (- 2) (1 4)))";
    let got = folded("(while lead 0.5)", sung, &[0.5, 1.5, 2.5, 3.5, 5.0]).unwrap();
    assert_eq!(got, [0.5, 0.5, own, own, 0.5]);
    // Two bars without the drums, two with them, two without.
    let scene = |role: &str, drums: &str| format!("(section 2 {role} (growl (hold 1)) {drums})");
    let hits = "(drums (loop (grid (kick \"X---------------\"))))";
    let lines = [scene("open", ""), scene("full", hits), scene("close", "")].concat();
    let at = |line: &Curve, bar: f64| {
        let pts = line.points();
        let k = pts.partition_point(|p| p.0.to_f64() <= bar);
        let k = k.clamp(1, pts.len() - 1);
        let ((a, x), (b, y)) = (pts[k - 1], pts[k]);
        let along = (bar - a.to_f64()) / (b.to_f64() - a.to_f64());
        x + (y - x) * along.clamp(0.0, 1.0) as f32
    };
    let near = |line: &Curve, own: f32, with: f32| {
        let half = 0.5 * (own + with);
        for (bar, want) in [
            (0.5, own),
            (1.5, half),
            (2.1, with),
            (2.9, with),
            (3.5, half),
            (4.1, own),
            (5.5, own),
        ] {
            let got = at(line, bar);
            assert!((got - want).abs() < 0.02, "bar {bar}: {got}, not {want}");
        }
    };
    let wide = |player: &str, sound: &str| *stripped(player, sound, &lines).unwrap().wide.unwrap();
    let plain = stripped("", "", &lines).unwrap();
    near(
        &wide("(wide (while (playing drums) 2))", ""),
        plain.track.width,
        2.0,
    );
    // (A pad: by itself, and as its line has it.)
    for (line, own) in [("", 1.3), ("(wide 1.6)", 1.6)] {
        let page = format!(
            "(phrase haze (dark-pads (wide (while (playing drums) 0.5))))
             (song t (bpm 120) (key d minor) (players (growl haze {line}) (drums tr808)) {lines})"
        );
        let p = piece_of("test", 0, page).unwrap();
        let (_, part, ..) = (p.score.parts().iter())
            .find(|p| p.0.starts_with("growl"))
            .unwrap();
        near(part.out().wide.as_ref().unwrap(), own, 0.5);
    }
    let loud = "(level (while (playing drums) -6))";
    near(
        &stripped(loud, "", &lines).unwrap().gain.unwrap(),
        0.0,
        -6.0,
    );
    // (How much of them the room hears each scene leans on as well: so it is what it
    // is with the same number written out. Of which nobody says any, none at all.)
    let room = |player: &str, sound: &str| {
        let strip = stripped(player, sound, &lines).unwrap();
        let ride = strip.rides.iter().find(|r| r.0 == Bus::Room);
        ride.unwrap().1.points().to_vec()
    };
    for (line, own) in [("(room -9)", -9), ("", -60)] {
        let left_out = room(line, "(room (while (playing drums) -20))");
        let written = room(line, &format!("(room (while (playing drums) -20 {own}))"));
        assert_eq!(left_out, written, "{line}");
        let other = room(line, "(room (while (playing drums) -20 -15))");
        assert_ne!(left_out, other, "{line}");
    }
}

/// A word of a sound at so many bars, in a page of one-bar scenes with these lines
/// before the second, the third and so on.
fn word_at(sound: &str, word: &str, lines: &[&str], bars: &[f64]) -> Vec<f32> {
    let scene = "(section 1 full (growl (hold 1)))";
    let page = format!(
        "(phrase yoi {sound}) (song t (bpm 120) (key d minor) (players (growl yoi)) {scene} {})",
        lines
            .iter()
            .map(|l| format!("{l} {scene} "))
            .collect::<String>()
    );
    let p = piece_of("test", 0, page.clone()).unwrap_or_else(|e| panic!("{e}: {page}"));
    let turned = (0..p.score.parts().len()).flat_map(|k| p.score.turned(k));
    let line = turned.into_iter().find(|t| t.word == word).unwrap();
    let bar = |b: &f64| Q::bars((b * 256.0) as i64).over(Q::bars(256)).unwrap();
    bars.iter().map(|b| line.at(bar(b)).unwrap()).collect()
}

/// A way goes on where another word of the sound is rewritten; and where it is itself,
/// it begins.
#[test]
fn a_way_goes_on_while_another_word_is_rewritten() {
    let near = |got: &[f32], want: &[f32]| {
        let same = got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.02);
        assert!(same, "{got:?}, not {want:?}");
    };
    let sound = "(smooth-growl (drive 3) (fold (ramp 2 0 0.8)))";
    let other = "(rewrite yoi (nudge drive 1))";
    let bars = &[0.5, 0.9, 1.5, 2.5];
    near(
        &word_at(sound, "fold", &[other, other], bars),
        &[0.2, 0.36, 0.6, 0.8],
    );
    let itself = "(rewrite yoi (set fold (ramp 1 0.8 0)))";
    near(
        &word_at(sound, "fold", &[itself, other], bars),
        &[0.2, 0.36, 0.4, 0.0],
    );
    let whole = "(smooth-growl (drive 3) (fold (ramp whole 0 0.8)))";
    near(
        &word_at(whole, "fold", &[other], &[0.5, 0.9, 1.5]),
        &[0.4, 0.72, 0.4],
    );
}

/// From one kind into another over some bars: every word of it goes from where it was to
/// where the kind has it; an edit of another word on the way does not throw it back; and
/// into a third it goes from where it is by then. Not into one with another voice.
#[test]
fn a_sound_goes_from_kind_to_kind() {
    let near = |what: &str, got: &[f32], want: &[f32]| {
        let same = got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.03);
        assert!(same, "{what}: {got:?}, not {want:?}");
    };
    let sound = "(torn-bass (drive 3) (bright 0.8))";
    let bars = &[0.5, 1.1, 1.9, 2.1, 2.9, 3.5, 4.5];
    let there = "(rewrite yoi (ringing 2))";
    let other = "(rewrite yoi (nudge drive 1))";
    // (Ringing is from -0.7 to -0.4 bright.)
    for way in [there, "(rewrite yoi (turned-into ringing 2))"] {
        let got = word_at(sound, "bright", &[way, other, "", ""], bars);
        let end = got[6];
        assert!((-0.7..=-0.4).contains(&end), "{got:?}");
        let along = |x: f32| 0.8 + (end - 0.8) * x;
        let want = [
            0.8,
            along(0.05),
            along(0.45),
            along(0.55),
            along(0.95),
            end,
            end,
        ];
        near("bright", &got, &want);
    }
    // Turned about halfway: from there, and not from where it began.
    let back = word_at(
        sound,
        "bright",
        &[there, "(rewrite yoi (half-open 1))", ""],
        bars,
    );
    let ringing = word_at(sound, "bright", &[there, "", "", ""], bars)[6];
    let half = 0.5 * (0.8 + ringing);
    assert!(
        (back[3] - (half + 0.1 * (back[5] - half))).abs() < 0.04,
        "{back:?}"
    );
    // What moves by itself does so less and less.
    let moving = "(torn-bass (bright (shape 0.8 0.8 0.4 0.4)))";
    let got = word_at(moving, "bright", &[there, "", ""], &[0.1, 0.7, 3.2, 3.8]);
    assert!(
        (got[0] - 0.8).abs() < 0.02 && (got[1] - 0.4).abs() < 0.02,
        "{got:?}"
    );
    assert!(
        got[2] == got[3] && (-0.7..=-0.4).contains(&got[2]),
        "{got:?}"
    );
    // And there it is as if it had gone at once.
    let bright = |way: &str| word_at(sound, "bright", &[way, "", ""], &[3.5]);
    assert_eq!(bright("(rewrite yoi ringing)"), bright(there));
    let refused = |sound: &str, edit: &str| {
        let scene = "(section 1 full (growl (hold 1)))";
        let page = format!(
            "(phrase yoi {sound}) (song t (bpm 120) (key d minor) (players (growl yoi))
               {scene} (rewrite yoi {edit}) {scene})"
        );
        piece_of("test", 0, page)
            .map(|_| ())
            .err()
            .unwrap_or_default()
    };
    let said = refused(sound, "(ringing 0)");
    assert!(said.contains("it takes some time"), "{said}");
    // (Hollow is voice 4.)
    let said = refused("(smooth-growl (voice 1))", "(hollow 2)");
    assert!(said.contains("another `voice`"), "{said}");
    for (sound, edit) in [
        ("(smooth-growl (voice 1))", "hollow"),
        ("(smooth-growl (voice 4))", "(hollow 2)"),
    ] {
        assert_eq!(refused(sound, edit), "");
    }
    // A ramp from one voice to another is the one, and then the other.
    let voice = word_at(
        "(smooth-growl (voice (ramp 2 1 4)))",
        "voice",
        &[""],
        &[0.5, 0.9, 1.1, 1.5],
    );
    assert_eq!(voice, [1.0, 1.0, 4.0, 4.0]);
}

/// Every kind of every row is told by its name alone, whatever the books call so;
/// but what the page itself calls so goes before it, if it is an edit.
#[test]
fn a_kind_is_a_word_in_a_rewrite_of_its_sound() {
    let made = |row: &str, edit: &str, before: &str| {
        let page = format!(
            "{before} (phrase s ({row})) (song t (bpm 120) (key d minor) (players (x s) (lead cello))
               (section 1 full (lead (tune (1 4)))) (rewrite s {edit}) (section 1 full (lead (tune (1 4)))))"
        );
        let song = song("t", &page, shelf).map_err(|e| e.to_string())?;
        Ok::<_, String>(song.versions.last().unwrap().text.clone())
    };
    let mut wrong = Vec::new();
    for (row, _) in all() {
        for (kind, line) in kinds_of(row) {
            match made(row, kind, "(use \"rewriting\")") {
                Ok(text) if line.iter().all(|l| text.contains(&format!("({} ", l.0))) => {}
                got => wrong.push(format!("{row}, {kind}: {got:?}")),
            }
        }
    }
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
    let (row, kind) = ("long-808", kinds_of("long-808")[0].0);
    for own in [
        format!("(phrase {kind} (set drive 9))"),
        format!("(op {kind} (m) here (set drive 9 m))"),
    ] {
        let text = made(row, kind, &own).unwrap();
        assert!(text.contains("(drive 9)"), "{own}: {text}");
    }
    let tune = made(row, kind, &format!("(phrase {kind} (tune (1 4)))")).unwrap();
    assert!(!tune.contains("tune"), "{tune}");
}

/// An edit that wants more than an instrument has gets what there is; the page says
/// so, and the way back begins there.
#[test]
fn a_rule_ends_where_its_word_does() {
    let bar = "(section 1 full (growl (tune (d2 4))))";
    let texts = |edits: &[&str]| -> Vec<String> {
        let each: String = edits
            .iter()
            .map(|e| format!("(rewrite yoi {e}) {bar} "))
            .collect();
        let page = format!(
            "(phrase yoi (smooth-growl (drive 4) (level 2)))
             (song t (bpm 120) (key d minor) (players (growl yoi)) {bar} {each})"
        );
        let p = piece_of("test", 0, page).unwrap();
        p.versions.iter().map(|v| v.text.clone()).collect()
    };
    let got = texts(&["(nudge drive 40)", "(nudge drive -3)", "(nudge level -90)"]);
    assert!(got[0].contains("(drive 24)"), "{got:?}");
    assert!(got[1].contains("(drive 21)"), "{got:?}");
    assert!(got[2].contains("(level -60)"), "{got:?}");
}

/// What a sound has a word at is asked for by its bare name, as it is set: what it
/// says, or what the instrument has by itself.
#[test]
fn a_knob_is_asked_for_by_name() {
    let made = |op: &str| {
        let page = format!(
            "(op gentler (m) here {op}) (phrase yoi (smooth-growl (drive 4)))
             (song t (bpm 120) (key d minor) (players (growl yoi)) (section 1 full (growl (tune (d2 4))))
               (rewrite yoi (gentler)) (section 1 full (growl (tune (d2 4)))))"
        );
        piece_of("test", 0, page).map(|p| p.versions.last().unwrap().text.clone())
    };
    let half = made("(set drive (* 1/2 (knob drive m)) m)").unwrap();
    assert!(half.contains("(drive 2)"), "{half}");
    let own = made("(set drive (knob drive (called m)) m)").unwrap();
    assert!(!own.contains("(drive 4)"), "{own}");
    let said = made("(set drive (knob nonsense m) m)").unwrap_err();
    assert!(said.contains("has no `nonsense` to set"), "{said}");
}

/// The strip of the first part of a page in which a growl is set so, and its sound.
fn stripped(player: &str, sound: &str, lines: &str) -> Result<Strip, String> {
    let page = format!(
        "(phrase yoi (smooth-growl {sound}))
         (song t (bpm 120) (key d minor) (players (growl yoi {player}) (drums tr808) (lead cello)) {lines})"
    );
    let p = piece_of("test", 0, page)?;
    let named = |(n, _): &&(&'static str, Part)| n.starts_with("growl");
    let part = p.score.parts().iter().find(named).unwrap();
    Ok(part.1.out().clone())
}

/// What moves on a strip is where it is said, is on top of what else moves there,
/// and jumps from the stroke on and not before it.
#[test]
fn a_strip_moves_as_it_is_written() {
    let scene = "(section 2 full (growl (tune (d2 8))) (drums (grid (kick \"X-------X-------\"))) (lead (tune (1 2) (- 2) (1 4))))";
    let at = |line: &Curve, beats: f64| {
        let t = beats / 4.0;
        let pts = line.points();
        let k = pts
            .partition_point(|p| p.0.to_f64() <= t)
            .min(pts.len() - 1)
            .max(1);
        let ((a, x), (b, y)) = (pts[k - 1], pts[k]);
        let along = ((t - a.to_f64()) / (b.to_f64() - a.to_f64())).clamp(0.0, 1.0) as f32;
        x + (y - x) * along
    };
    let near = |line: &Curve, want: &[(f64, f32)], within: f32| {
        for (beats, to) in want {
            let got = at(line, *beats);
            assert!(
                (got - to).abs() <= within,
                "at beat {beats}: {got}, not {to}"
            );
        }
    };
    // Back while the tune sings; and a kick's is not before the kick.
    let gain = |player: &str, sound: &str, lines: &str| {
        *stripped(player, sound, lines).unwrap().gain.unwrap()
    };
    near(
        &gain("(level (while lead -6 0))", "", scene),
        &[(1.0, -6.0), (3.0, 0.0), (5.0, -6.0)],
        0.01,
    );
    let ducked = gain("(level (hit-by kick 0 -9))", "", scene);
    near(
        &ducked,
        &[(1.99, 0.0), (2.02, -8.6), (2.25, -4.5), (3.0, 0.0)],
        0.3,
    );
    // The sound's is on top of the player's, and is rewritten.
    let two = format!("{scene} (rewrite yoi (set level -4)) {scene}");
    near(
        &gain("(level (while lead -6 0))", "(level 2)", &two),
        &[(1.0, -4.0), (3.0, 2.0), (9.0, -10.0), (11.0, -4.0)],
        0.01,
    );
    // Into the room, and what is cut goes by octaves.
    let s = stripped(
        "(room (ramp 2 -30 -10)) (cut (ramp 2 50 800))",
        "(top 3000)",
        scene,
    )
    .unwrap();
    let room = &s.rides.iter().find(|r| r.0 == Bus::Room).unwrap().1;
    // (Where it stands is the scene's own business, too.)
    let from = at(room, 0.0);
    near(room, &[(4.0, from + 10.0), (8.0, from + 20.0)], 0.1);
    near(&s.highpass, &[(0.0, 50.0), (4.0, 200.0), (8.0, 800.0)], 8.0);
    near(&s.lowpass, &[(4.0, 3_000.0)], 1.0);
    // From side to side and back, all of them; and out from the middle.
    let s = stripped("(pan (ripple 2 -1 1))", "", scene).unwrap();
    near(
        &s.pan.unwrap(),
        &[(0.0, -1.0), (2.0, 0.0), (4.0, 1.0), (6.0, 0.0)],
        0.02,
    );
    near(
        &s.wide.unwrap(),
        &[(0.0, 0.0), (2.0, s.track.width), (4.0, 0.0)],
        0.03,
    );
    near(
        &s.gain.unwrap(),
        &[(0.0, 3.01), (2.0, 0.0), (4.0, 3.01)],
        0.1,
    );
    let s = stripped("", "(wide (ramp 2 0 2)) (pan 0.5)", scene).unwrap();
    near(
        &s.wide.unwrap(),
        &[(0.0, 0.0), (4.0, 1.0), (7.9, 1.97)],
        0.02,
    );
    assert!(s.gain.is_none(), "who stands still is as loud as ever");
    // Still ones are where they always were.
    let still = stripped("(level 3) (room -12) (cut 90)", "", scene).unwrap();
    assert!(still.gain.is_none() && still.track.room == Some(-12.0));
    for (player, sound, why) in [
        ("(level (ramp 1 0 40))", "", "goes from -60 to 24, not 40"),
        ("(pan (ripple 1 -2 1))", "", "goes from -1 to 1, not -2"),
        ("(place (ripple 1 0 1) 1 1)", "", "should be a number"),
        ("", "(top 9)", "goes from 200 to 18000"),
    ] {
        let said = stripped(player, sound, scene).map(|_| ()).unwrap_err();
        assert!(said.contains(why), "{player}{sound}: {said}");
    }
}

/// The power of the left side of a song's bars, and of the right, and of what is not
/// the same on both (dB).
fn sided(player: &str, settings: &str, more: &str, bars: std::ops::Range<usize>) -> [f64; 3] {
    let page = format!(
        "(song t (bpm 120) (key d minor) {more} (players (x {player} {settings}))
         (section 4 full (x (loop (hold 1)))))"
    );
    let audio = render(&piece_of("test", 0, page).unwrap().score, 0.0).unwrap();
    let bar = audio.len() / 8;
    let part = &audio[2 * bar * bars.start..2 * bar * bars.end];
    let db = |of: &dyn Fn(&[f32]) -> f32| {
        let sum: f64 = part.chunks(2).map(|x| f64::from(of(x)).powi(2)).sum();
        10.0 * (sum / (part.len() / 2) as f64 + 1e-12).log10()
    };
    [db(&|x| x[0]), db(&|x| x[1]), db(&|x| (x[0] - x[1]) / 2.0)]
}

/// Who goes from one side to the other is heard on the one and then on the other,
/// and about as loud in between: with a room around them, and on a stage.
#[test]
fn a_player_crosses_from_side_to_side() {
    let all = |s: [f64; 3]| 10.0 * (10f64.powf(s[0] / 10.0) + 10f64.powf(s[1] / 10.0)).log10();
    for more in ["", "(stage)"] {
        let still = sided("supersaw-pad", "", more, 1..3);
        let way = "(pan (ramp 4 -1 1))";
        let [first, middle, last] =
            [0..1, 1..3, 3..4].map(|bars| sided("supersaw-pad", way, more, bars));
        println!("{more}: still {still:.1?}, crossing {first:.1?} {middle:.1?} {last:.1?}");
        assert!((still[0] - still[1]).abs() < 2.0, "{still:?}");
        assert!(
            first[0] - first[1] > 4.0 && last[1] - last[0] > 4.0,
            "{more}"
        );
        for s in [middle, last] {
            assert!(
                (all(s) - all(still)).abs() < 2.5,
                "{more}: {s:?}, {still:?}"
            );
        }
    }
}

/// `wide` is heard: nothing is left of what differs from side to side, or more.
#[test]
fn a_player_grows_wide() {
    let of = |wide: &str| sided("supersaw-pad", wide, "", 1..3)[2];
    let (shut, own, open) = (of("(wide 0)"), of("(wide 1)"), of("(wide 2)"));
    let moved = of("(wide (ramp 1 0 2))");
    println!("side: {shut:.1} shut, {own:.1} own, {open:.1} open, {moved:.1} opened");
    assert!(shut < own - 6.0 && open > own + 2.0, "{shut} {own} {open}");
    assert!((moved - open).abs() < 1.0, "{moved} {open}");
}

/// A scene whose players all step back is as much quieter to who balances the
/// scenes: it is not made up for as if nobody had said it.
#[test]
fn a_level_that_moves_is_heard_in_the_scenes() {
    let loud = |level: &str| {
        let page = format!(
            "(song t (bpm 120) (key d minor) (players (growl smooth-growl {level}))
             (section 4 full (growl (tune (d2 16)))) (section 4 full (growl (tune (d2 16)))))"
        );
        let audio = render(&piece_of("test", 0, page).unwrap().score, 0.0).unwrap();
        let half = audio.len() / 4 * 2;
        let power =
            |a: &[f32]| a.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / a.len() as f64;
        10.0 * (power(&audio[half..]) / power(&audio[..half])).log10()
    };
    let (even, down) = (loud(""), loud("(level (+ 0 (ramp 4 0 -8)))"));
    println!(
        "the second scene against the first: {even:.1} dB, and {down:.1} once it has gone down"
    );
    assert!(down < even - 2.0, "{even:.1} {down:.1}");
}

/// A scene swings as it says, a machine and somebody at a kit, and the next one as
/// the song does again.
#[test]
fn a_scene_swings_as_it_says() {
    for kit in ["tr808", "tight-kit"] {
        let bar = "(drums (loop (grid (hats \"xxxxxxxxxxxxxxxx\"))))";
        let page = format!(
            "(song t (bpm 100) (key d minor) (players (drums {kit}))
             (section 2 full {bar}) (section 2 full (swing 66) {bar}) (section 2 full {bar}))"
        );
        let p = piece_of("test", 0, page).unwrap();
        let Part::Voiced { voice, .. } = &p.score.parts()[0].1 else {
            panic!("no kit");
        };
        let mut late = [(0.0, 0); 3];
        for (at, _, _) in voice.placed() {
            // (How far behind its own sixteenth: every second one is asked.)
            let step = 16.0 * at.to_f64();
            let own = (step - 0.15).round();
            let scene = (own / 32.0).floor() as usize;
            if (own as i64) % 2 == 1 && scene < 3 {
                late[scene].0 += step - own;
                late[scene].1 += 1;
            }
        }
        let late = late.map(|(sum, many)| sum / f64::from(many.max(1)));
        println!("{kit}: {late:.2?} of a sixteenth late");
        assert!(
            late[0].abs() < 0.12 && late[2].abs() < 0.12,
            "{kit}: {late:?}"
        );
        assert!((late[1] - 0.32).abs() < 0.12, "{kit}: {late:?}");
    }
}

/// A scene can go half as fast over the song's own clock, chords and rewritings and
/// all, and in triplets; and the next one goes as the song does.
#[test]
fn a_scene_has_a_pace_of_its_own() {
    let page = |says: &str| {
        format!(
            "(use \"rewriting\") (phrase way (chords (1 4) (5 4))) (phrase t (tune (1 1) (2 1) (3 2)))
             (song t (bpm 120) (key d minor) (players (lead cello) (sub long-808) (drums tr808))
               (section 6 full {says} (over (loop way)) (lead (loop t)) (sub (low (low (loop (roots way)))))
                 (drums (loop (grid (kick \"X-------X-------\")))) (at 2 (rewrite t (moved 1))))
               (section 2 full (lead (loop t))))"
        )
    };
    let heard = |says: &str, who: &str| -> Vec<(f64, f32)> {
        let s = song("t", &page(says), shelf).unwrap();
        assert_eq!(s.music.len.0, Q::bars(8), "{says}");
        let mut all: Vec<(f64, f32)> = (s.music.events.iter())
            .filter(|e| e.part.as_deref() == Some(who))
            .filter_map(|e| match e.what {
                What::Note { pitch, .. } => Some((e.at.to_f64(), pitch)),
                What::Hit { .. } => Some((e.at.to_f64(), 0.0)),
                _ => None,
            })
            .collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all
    };
    for (says, speed) in [
        ("(pace 1/2)", 0.5),
        ("(pace 2/3)", 2.0 / 3.0),
        ("(pace 3/2)", 1.5),
    ] {
        for who in ["lead", "sub", "drums"] {
            let scene = |all: Vec<(f64, f32)>, to: f64| -> Vec<(f64, f32)> {
                all.into_iter().filter(|n| n.0 < to - 1e-6).collect()
            };
            // (What the song's own bars would have had, as far as the scene gets.)
            let own: f64 = 6.0 * speed;
            let mut plain = heard("", who);
            if own > 6.0 {
                plain = heard("", who).into_iter().filter(|n| n.0 < 6.0).collect();
            }
            let plain = scene(plain, own.min(6.0));
            let got = scene(heard(says, who), own.min(6.0) / speed);
            assert_eq!(got.len(), plain.len(), "{says} {who}: {got:?} {plain:?}");
            for (a, b) in got.iter().zip(&plain) {
                assert!(
                    (a.0 * speed - b.0).abs() < 1e-3 && a.1 == b.1,
                    "{says} {who}: {a:?} {b:?}"
                );
            }
        }
        // The next scene is as it ever was, but for how far the tune has got.
        let after = |says: &str| -> Vec<f64> {
            let all = heard(says, "lead").into_iter();
            all.map(|n| n.0).filter(|t| *t >= 6.0 - 1e-6).collect()
        };
        assert_eq!(after(says), after(""), "{says}");
    }
    let s = song("t", &page("(pace 1/2)"), shelf).unwrap();
    assert_eq!(
        s.versions[0].from, 2.0,
        "the second bar of its own is the third there is"
    );
    for (says, why) in [
        ("(pace 5/7)", "1/2, 2/3, 3/4, 4/3, 3/2 or 2"),
        ("(pace 3/4)", "a number of bars that 4 goes into"),
        ("(pace 2) (pace 2)", "says `pace` once"),
        ("(bpm 63)", "(pace 1/2) is the nearest"),
        ("(bpm 170)", "(pace 3/2) is the nearest"),
    ] {
        let said = song("t", &page(says), shelf).map(|_| ()).unwrap_err();
        assert!(said.to_string().contains(why), "{says}: {said}");
    }
}

/// An echo comes as far apart as the scene says, and no nearer to for ever than it may;
/// where its time changes nothing is heard of the old one, and no pitch bends.
#[test]
fn an_echo_comes_as_a_scene_says() {
    let made = |song: &str, second: &str| {
        let page = format!(
            "(song t (bpm 120) (key d minor) {song} (players (drums tr808 (echo 0) (room -60)))
             (section 2 full (drums (grid (snare \"X-------|--------\"))))
             (section 2 full {second} (drums (grid (snare \"X-------|--------\")))))"
        );
        piece_of("test", 0, page)
    };
    // How loud 20 ms are, so many beats after the stroke of the second scene.
    let after = |song: &str, second: &str| {
        let audio = render(&made(song, second).unwrap().score, 0.0).unwrap();
        move |beats: f64| {
            let at = ((8.0 + beats) * 0.5 * f64::from(RATE)) as usize;
            let some = &audio[2 * at..2 * (at + RATE as usize / 50)];
            let power = some.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>();
            10.0 * (power / some.len() as f64 + 1e-12).log10()
        }
    };
    let (own, third) = (after("", ""), after("", "(echoes 1/3 0.7)"));
    println!(
        "3/4: {:.1} {:.1}; 1/3: {:.1} {:.1}",
        own(0.76),
        own(0.68),
        third(0.68),
        third(0.76)
    );
    assert!(
        own(0.76) > own(0.68) + 10.0,
        "its own is three quarters of a beat"
    );
    assert!(
        third(0.68) > own(0.68) + 10.0,
        "and here the second of a third"
    );
    let (dry, long) = (after("", "(echoes 1/2 0)"), after("", "(echoes 1/2 0.85)"));
    assert!(
        long(3.01) > dry(3.01) + 10.0,
        "{:.1} {:.1}",
        long(3.01),
        dry(3.01)
    );
    // The song's own, said once; and a scene that says the same changes nothing.
    let song = after("(echoes 1/3 0.7)", "");
    assert!((song(0.68) - third(0.68)).abs() < 1.5);
    let same = made("", "(echoes 3/4 0.35)").unwrap();
    assert!(same.score.chart.desk.echo_time.points().is_empty());
    for (says, why) in [
        ("(echoes 9)", "1/8 of a beat to 4.0 beats, not 9"),
        ("(echoes 1/2 0.95)", "0 to 0.85 comes back"),
        ("(echoes 1/2) (echoes 1)", "says `echoes` once"),
    ] {
        let said = made("", says).map(|_| ()).unwrap_err();
        assert!(said.contains(why), "{says}: {said}");
    }
}

/// A player can have an echo to themselves: it is theirs alone, two of a song may, and
/// who says nothing has the one all share, to the bit.
#[test]
fn an_echo_of_ones_own() {
    let made = |players: &str, more: &str| {
        let page = format!(
            "(phrase clatter (tr808 (echoes 1/3 0.7)))
             (song t (bpm 120) (key d minor) (players {players})
               (section 2 full (drums (grid (snare \"X-------|--------\"))) (lead (rest 8))) {more})"
        );
        piece_of("test", 0, page)
    };
    let after = |players: &str| {
        let audio = render(&made(players, "").unwrap().score, 0.0).unwrap();
        move |beats: f64| {
            let at = (beats * 0.5 * f64::from(RATE)) as usize;
            let some = &audio[2 * at..2 * (at + RATE as usize / 50)];
            let power = some.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>();
            10.0 * (power / some.len() as f64 + 1e-12).log10()
        }
    };
    let shared = after("(drums tr808 (echo 0) (room -60)) (lead cello)");
    for own in [
        "(drums tr808 (echo 0) (room -60) (echoes 1/3 0.7)) (lead cello)",
        "(drums clatter (echo 0) (room -60)) (lead cello)",
    ] {
        let own = after(own);
        println!(
            "shared {:.1} {:.1}, own {:.1} {:.1}",
            shared(0.68),
            shared(0.76),
            own(0.68),
            own(0.76)
        );
        assert!(
            own(0.68) > shared(0.68) + 10.0,
            "the second of a third of a beat"
        );
        assert!(
            own(0.76) < shared(0.76) - 3.0 || own(1.51) < shared(1.51) - 3.0,
            "and not the other's"
        );
    }
    // Somebody else's own echo leaves the drums as they were.
    let other = made(
        "(drums tr808 (echo -10)) (lead cello (echoes 1/2 0.5))",
        "(section 1 full (lead (tune (1 4))))",
    )
    .unwrap();
    assert_eq!(other.score.chart.desk.echoes.len(), 1);
    let strips: Vec<Option<usize>> = (other.score.parts().iter())
        .map(|(_, part)| part.out().own_echo)
        .collect();
    assert!(
        strips.contains(&None) && strips.contains(&Some(0)),
        "{strips:?}"
    );
    // To the bit: two bars of drums alone, the cello after them with and without its own.
    let drums_alone = |drums: &str, lead: &str| {
        let p = made(
            &format!("(drums tr808 (echo -6) {drums}) (lead cello {lead})"),
            "(section 1 full (lead (tune (1 4))))",
        )
        .unwrap();
        let audio = render(&p.score, 0.0).unwrap();
        let bits = audio[..7 * RATE as usize].iter().map(|x| x.to_bits());
        (p.score.chart.desk.echoes.len(), bits.collect::<Vec<u32>>())
    };
    let ((none, today), (one, beside)) = (drums_alone("", ""), drums_alone("", "(echoes 1/2 0.5)"));
    assert_eq!((none, one), (0, 1));
    assert!(today == beside, "another's own echo is heard in the drums");
    // (And it would be seen: with one like the shared one, but theirs, they differ.)
    assert!(today != drums_alone("(echoes 3/4 0.35)", "").1);
    // It begins across from its player, and leans to neither side of one in the middle;
    // and the more comes back the less is given in.
    let desk = |line: &str| {
        let p = made(&format!("(drums tr808 {line}) (lead cello)"), "").unwrap();
        let e = p.score.chart.desk.echoes[0].clone();
        (e.right, e.even, e.heard.points()[0].1)
    };
    let near = |a: f32, b: f32| (a - b).abs() < 0.05;
    let (right, even, less) = desk("(pan -0.4) (echoes 1/2 0.7)");
    assert!(
        right && even == 0.0 && near(less, -2.36),
        "{right} {even} {less}"
    );
    let (right, even, less) = desk("(pan 0.4) (echoes 1/2 0.35)");
    assert!(
        !right && even == 0.0 && near(less, 0.0),
        "{right} {even} {less}"
    );
    let (_, even, less) = desk("(echoes 1/2 0.7)");
    assert!(near(even, 0.44) && near(less, 0.32), "{even} {less}");
    let sides = |line: &str| {
        let p = made(
            &format!("(drums tr808 (echo 0) (room -60) {line}) (lead cello)"),
            "",
        )
        .unwrap();
        let audio = render(&p.score, 0.0).unwrap();
        // (The first repeat, half a beat after the stroke.)
        let at = (0.505 * 0.5 * f64::from(RATE)) as usize;
        let of = |k: usize| {
            audio[2 * at..2 * (at + RATE as usize / 25)]
                .iter()
                .skip(k)
                .step_by(2)
                .map(|x| f64::from(*x).powi(2))
                .sum::<f64>()
        };
        10.0 * (of(1) / of(0)).log10()
    };
    let (from_left, from_right) = (
        sides("(pan -0.4) (echoes 1/2 0.5)"),
        sides("(pan 0.4) (echoes 1/2 0.5)"),
    );
    println!(
        "the first repeat, right over left: {from_left:.1} dB of one on the left, {from_right:.1} on the right"
    );
    assert!(
        from_left > 3.0 && from_right < -3.0,
        "{from_left:.1} {from_right:.1}"
    );
    // All of them together, from the first on, of one in the middle: even for a tune.
    // (And nearly for a snare, which loses more of itself each time round.)
    let lean = |who: &str, plays: &str| {
        let page = format!(
            "(song t (bpm 120) (key d minor) (players (x {who} (echo 0) (room -60) (echoes 1/2 0.7)))
               (section 2 full (x {plays})))"
        );
        let audio = render(&piece_of("test", 0, page).unwrap().score, 0.0).unwrap();
        let from = (0.5 * 0.5 * f64::from(RATE)) as usize;
        let of = |k: usize| -> f64 {
            let side = audio[2 * from..].iter().skip(k).step_by(2);
            side.map(|x| f64::from(*x).powi(2)).sum()
        };
        10.0 * (of(1) / of(0)).log10()
    };
    let tune = lean("square-lead", "(tune (1 1/4) (- 31/4))");
    let snare = lean("tr808", "(grid (snare \"X-------|--------\"))");
    println!("and in all, of one in the middle: {tune:.1} dB for a tune, {snare:.1} for a snare");
    assert!(tune.abs() < 1.0, "{tune:.1}");
    assert!((-2.0..1.0).contains(&snare), "{snare:.1}");
    // It can be rewritten; and a third is refused by name.
    let turned = made(
        "(drums clatter) (lead cello)",
        "(rewrite clatter (set echoes 1/2)) (section 1 full (drums (grid (snare \"X-------\"))))",
    )
    .unwrap();
    assert_eq!(turned.score.chart.desk.echoes[0].time.points().len(), 3);
    let three = made(
        "(drums tr808 (echoes 1/3)) (lead cello (echoes 1/2)) (held dark-pads (echoes 1))",
        "(section 1 full (lead (tune (1 4))) (held (hold 1)))",
    );
    let said = three.map(|_| ()).unwrap_err();
    assert!(
        said.contains("held would be the third") && said.contains("drums and lead"),
        "{said}"
    );
}

/// Of an echo that is still sounding nothing goes over into a scene whose echo comes
/// at another time: not as it was, and not at the new time.
#[test]
fn an_old_echo_is_let_go() {
    // The last beat of the first scene is struck, and nobody plays in the second.
    let heard = |second: &str| {
        let page = format!(
            "(song t (bpm 120) (key d minor) (echoes 1/2 0.85) (players (drums tr808 (echo 0) (room -60)))
             (section 2 full (drums (seq (rest 4) (grid (snare \"--------|----X---\")))))
             (section 2 full {second} (drums (rest 8))))"
        );
        let audio = render(&piece_of("test", 0, page).unwrap().score, 0.0).unwrap();
        // The loudest tenth of a second from a quarter of a beat into it.
        let from = (8.25 * 0.5 * f64::from(RATE)) as usize;
        let power =
            |x: &[f32]| x.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / x.len() as f64;
        let most = audio[2 * from..]
            .chunks(RATE as usize / 5)
            .map(power)
            .fold(0.0, f64::max);
        10.0 * (most + 1e-12).log10()
    };
    let (goes_on, gone) = (heard(""), heard("(echoes 1/3 0.85)"));
    println!("into the next scene: {goes_on:.1} dB as it was, {gone:.1} at another time");
    assert!(
        goes_on > -50.0,
        "the echo itself is to be heard: {goes_on:.1}"
    );
    assert!(gone < goes_on - 30.0, "{gone:.1}, {goes_on:.1}");
}

/// A song that is over is over, however long the echo its page has asked for: of the song,
/// of its last scene or of a player's own. It is heard at the end, and then let go.
#[test]
fn a_long_echo_ends_with_its_song() {
    for (song, scene, own) in [
        ("(echoes 1 0.85)", "", ""),
        ("", "(echoes 1 0.85)", ""),
        ("", "", "(echoes 1 0.85)"),
    ] {
        let page = format!(
            "(song t (bpm 120) (key d minor) {song} (players (drums tr808 (echo 0) (room -60) {own}))
             (section 2 full {scene} (drums (grid (snare \"--------|----X---\")))))"
        );
        let audio = render(&piece_of("test", 0, page).unwrap().score, 4.5).unwrap();
        // (It ends at 4 s; a beat is half a second.)
        let power = |from: f64| {
            let at = (from * f64::from(RATE)) as usize;
            let some = &audio[2 * at..2 * (at + RATE as usize / 2)];
            let power = some.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>();
            10.0 * (power / some.len() as f64 + 1e-12).log10()
        };
        let (at_the_end, after) = (power(4.0), power(7.75));
        println!("{song}{scene}{own}: {at_the_end:.1} dB as it ends, {after:.1} two bars later");
        // (A player's own is given in more softly, the more of it comes back.)
        assert!(at_the_end > -60.0, "{at_the_end:.1}");
        // (Of itself it would have lost some 30 by then.)
        assert!(after < at_the_end - 45.0, "{at_the_end:.1} {after:.1}");
    }
}

/// What a scene says of itself is no player: an edit of its form leaves it as it is,
/// and does not count it among who is there.
#[test]
fn a_scenes_own_words_are_nobodys_line() {
    let made = |edit: &str| {
        let page = format!(
            "(use \"forms\") (phrase air (section 4 still 0.3 (louder -2) (swing 60) (pace 1/2) (echoes 1/3 0.6) (lead (loop (tune (1 4)))) (held (loop (hold 1)))))
             (song t (bpm 120) (key d minor) (players (lead cello) (held dark-pads)) air (rewrite air {edit}) air)"
        );
        let p = piece_of("test", 0, page).unwrap_or_else(|e| panic!("{edit}: {e}"));
        p.versions.last().unwrap().text.clone()
    };
    for edit in [
        "longer",
        "(hotter 0.1)",
        "(as-a close)",
        "let-go",
        "(left-by held)",
    ] {
        let text = made(edit);
        for own in [
            "(louder -2)",
            "(swing 60)",
            "(pace 1/2)",
            "(echoes 1/3 0.6)",
        ] {
            assert!(text.contains(own), "{edit}: {text}");
        }
    }
    assert!(made("let-go").contains("(leave 4"));
    // (The last player stays, whatever else is said.)
    assert!(made("(left-by held) (left-by lead)").contains("(lead "));
}

/// A scene can be louder or quieter as a whole, and nobody evens it out again.
#[test]
fn a_scene_is_as_loud_as_it_says() {
    let made = |says: &str| {
        let scene = "(growl (tune (d2 16))) (lead (tune (1 16)))";
        let page = format!(
            "(song t (bpm 120) (key d minor) (players (growl smooth-growl) (lead cello))
             (section 4 full 0.8 {scene}) (section 4 full 0.8 {says} {scene}))"
        );
        piece_of("test", 0, page)
    };
    let second = |says: &str| {
        let audio = render(&made(says).unwrap().score, 0.0).unwrap();
        let half = audio.len() / 4 * 2;
        let power =
            |a: &[f32]| a.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / a.len() as f64;
        10.0 * (power(&audio[half..]) / power(&audio[..half])).log10()
    };
    let (even, down) = (second(""), second("(louder -8)"));
    println!("the second scene: {even:.1} dB, and {down:.1} where it is to be 8 less");
    assert!(down < even - 5.0, "{even:.1} {down:.1}");
    for (says, why) in [
        ("(louder 40)", "louder goes from -24 to 6, not 40"),
        ("(louder 1) (louder 2)", "says `louder` once"),
        ("(swing 90)", "swing goes from 50 to 75, not 90"),
    ] {
        let said = made(says).map(|_| ()).unwrap_err();
        assert!(said.contains(why), "{says}: {said}");
    }
}

/// What a player's level is worth to a scene is the mean of it over each note, not
/// where it happens to be in the middle.
#[test]
fn a_held_note_under_four_kicks_is_a_little_quieter() {
    let page = "(song t (bpm 120) (key d minor) (players (held dark-pads (level (hit-by kick 0 -9))) (drums tr808))
        (section 1 full (held (hold 1)) (drums (grid (kick \"X---X---X---X---\")))))";
    let s = song("t", page, shelf).unwrap();
    let bar = (Q::ZERO, Q::BAR);
    let by = super::super::strip::level(&s.players[0].strip_goes, bar);
    assert!((by + 1.48).abs() < 0.05, "{by:.2} dB");
}

/// Until a sound says how much of it the room hears, the room hears what its notes
/// ask for: what is far away stays far.
#[test]
fn a_room_said_later_takes_none_away_before() {
    let scene = "(section 2 full (growl (far (tune (d2 8)))) (drums (grid (kick \"X---\"))) (lead (rest 8)))";
    let room = |lines: &str| {
        let s = stripped("", "(drive 1)", lines).unwrap();
        s.rides.iter().find(|r| r.0 == Bus::Room).unwrap().1.clone()
    };
    let (never, later) = (
        room(&format!("{scene} {scene}")),
        room(&format!("{scene} (rewrite yoi (set room -5)) {scene}")),
    );
    let first = |l: &Curve| l.points().iter().find(|p| p.0 >= Q::ZERO).unwrap().1;
    assert!(
        (first(&never) - first(&later)).abs() < 0.01,
        "{never:?} {later:?}"
    );
    assert!(first(&never) > -20.0, "{never:?}");
    let last = |l: &Curve| l.points().last().unwrap().1;
    assert!(last(&later) > last(&never) + 5.0, "{never:?} {later:?}");
}

/// However many ask for more, a strip gives what it has; and a strip nobody hears
/// is not moved in silence.
#[test]
fn a_strip_ends_somewhere_and_says_whose_it_is() {
    let loud =
        "(section 1 full (growl (tune (d2 4))) (drums (grid (kick \"X---\"))) (lead (rest 4)))";
    let gain = *stripped("(level (ramp 1 0 24))", "(level 20)", loud)
        .unwrap()
        .gain
        .unwrap();
    assert!(gain.points().iter().all(|p| p.1 <= 24.0), "{gain:?}");
    let page = "(phrase print (reel 120 0.2 (lead (tune (1 4)))))
        (song t (bpm 120) (key d minor) (players (lead cello (level (ramp 1 0 -9))) (v tape-deck))
          (section 1 full (v print)))";
    let said = piece_of("test", 0, page.to_owned())
        .map(|_| ())
        .unwrap_err();
    assert!(said.contains("only heard from tape"), "{said}");
}

/// Who is heard from tape is recorded with the sound they have when it is first
/// heard, whichever way they get onto it: and a tape taken stays as it was taken.
#[test]
fn a_tape_is_taken_with_the_sounds_of_who_is_on_it() {
    let text = "(phrase bowed (cello (bow-force 1.4)))
        (phrase first (reel 120 0.2 (lead (tune (1 4)))))
        (phrase later (reel 120 0.2 (lead (tune (5 4)))))
        (song t (bpm 120) (key d minor) (players (lead bowed) (deck tape-deck))
          (section 2 full (deck first)) (rewrite bowed (set bow-force 0.8))
          (section 2 full (deck first)) (section 2 full (deck later)))";
    let p = piece_of("test", 0, text.to_owned()).unwrap();
    let mut forces = Vec::new();
    for (_, part) in p.score.parts() {
        let Part::Tape { tape, .. } = part else {
            panic!("somebody plays live");
        };
        let line = (tape.take.turned(0).into_iter()).find(|t| t.word == "bow-force");
        forces.push(line.unwrap().at(Q::ratio::<1, 2>()).unwrap());
    }
    assert_eq!(forces, [1.4, 0.8]);
    lower_unrecorded(&p.score).unwrap();
    // (Songs of four bars and more: a take is never shorter.)
    // Dealt by a book: a drummer in the music's own reel, and one with a tape.
    let text = "(song t (bpm 160) (key d minor)
        (players (drums tight-kit) (other kit (tape 140 0.3)) (keys grand))
        (section 2 full (drums (reel 150 0.2 (drums (grid (kick \"X-------\"))))))
        (section 2 full (other (reel 140 0.3 (grid (snare \"X-------\"))))))";
    let takes = |number: u64| {
        let made = dressed(&read("t", text).unwrap(), Song { book: 7, number }).unwrap();
        let p = piece_of("test", 0, page(&made)).unwrap();
        lower_unrecorded(&p.score).unwrap();
        let turned = p.score.parts().iter().filter_map(|(_, part)| match part {
            Part::Tape { tape, .. } => Some(tape.take.turned(0)),
            _ => None,
        });
        turned.collect::<Vec<_>>()
    };
    let (one, two) = (takes(0), takes(1));
    assert_eq!((one.len(), two.len()), (2, 2));
    for (a, b) in one.iter().zip(&two) {
        assert!(!a.is_empty() && a != b, "{a:?} {b:?}");
    }
}
