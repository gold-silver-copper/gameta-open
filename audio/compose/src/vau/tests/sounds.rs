//! Whoever is hired has a sound of their own, and no two songs side by side the
//! same.

use super::super::books::{shelf, write_as};
use super::super::play::{Instrument, instrument, score};
use super::super::read::{page, read};
use super::super::sounds::{Song, dressed};
use super::super::turned::knobs;
use super::super::{piece_of, song};
use crate::pattern::lower::RATE;
use crate::pattern::measure::render;
use crate::pattern::time::Q;
use crate::pattern::tower::genre::{OWN, Sound};
use dsp::wobble::Patch;
use std::collections::{BTreeMap, BTreeSet};
use synth::instruments::Kind;
use synth::instruments::node::sounds::{Draw, Line, all};
use synth::instruments::node::wobble::WobblePreset;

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
fn songs_near_each_other_have_other_sounds_and_a_song_its_own() {
    let pages: Vec<String> = (0..16)
        .map(|n| write_as("dubstep", "brostep", n).unwrap())
        .collect();
    assert_eq!(pages[3], write_as("dubstep", "brostep", 3).unwrap());
    let sound = |p: &String| {
        let from = p.find("(phrase growl-sound").unwrap();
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
        let lines: Vec<&str> = made.split("(rewrite growl-sound").collect();
        assert_eq!(lines.len(), 3, "{made}");
        let (second, third) = (lines[1], lines[2].trim_start());
        assert!(
            second.contains("(set fold") && second.contains("(set spread"),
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

/// How far each of these is from the one `gap` after it (dB).
fn apart(sounds: &[Vec<f32>], gap: usize, floor: f64) -> Vec<f64> {
    let ears: Vec<Vec<f64>> = sounds.iter().map(|a| ear(a, floor)).collect();
    let far = |(a, b): (&Vec<f64>, &Vec<f64>)| {
        let all: f64 = a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum();
        (all / a.len() as f64).sqrt()
    };
    ears.iter().zip(&ears[gap..]).map(far).collect()
}

/// The riff every instrument of a chair is asked by, as far as it can play it.
fn line(word: &str, chair: Kind) -> &'static str {
    match (instrument(word).unwrap().0, chair) {
        (Instrument::Sound(Sound::Wub(_) | Sound::Formant(..)), _) => {
            "(wobbled (rates 4) (low (low (tune (1 1) (1 1) (5 1) (4 1)))))"
        }
        (Instrument::Noise(_), _) => "(rise 1)",
        (Instrument::Gabber(_), _) => "(grid (kick \"X---X---X---X---\"))",
        (_, Kind::Bass) => "(low (low (tune (1 1) (5 1/2) (4 1/2) (1 1) (3 1))))",
        (_, Kind::Drums) => {
            "(grid (kick \"X-------X-------\") (snare \"----X-------X---\") (hats \"x-x-x-x-x-x-x-x-\"))"
        }
        (_, Kind::Pad | Kind::Chords) => "(low (chords (1 2) (5 2)))",
        (_, Kind::Lead | Kind::Colour) => "(tune (1 1) (3 1/2) (5 1/2) (8 1) (5 1))",
    }
}

/// A bar of the same riff by this instrument as each of these songs has it, and
/// nothing else of theirs: no level, no room.
fn riffs(word: &str, chair: Kind, numbers: impl Iterator<Item = u64>) -> Vec<Vec<f32>> {
    let line = line(word, chair);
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
/// sound? One style is heard with one to five numbers from song to song, so it is
/// asked at every such distance. Every row that says what is drawn of it is asked,
/// one riff at the same loudness: 3 dB apart in the mean, no two side by side
/// nearer than 1.5, and none that is heard next nearer than 1.
#[test]
fn eight_songs_in_a_row_have_eight_sounds() {
    let least = |far: &[f64]| far.iter().copied().fold(f64::INFINITY, f64::min);
    let mut wrong = Vec::new();
    for (row, draws) in all() {
        let word = row.replace(' ', "-");
        let Some((_, chair)) = instrument(&word).filter(|_| !draws.is_empty()) else {
            continue;
        };
        let sounds = riffs(&word, chair, 93_040..93_048);
        let each: Vec<Vec<f64>> = (1..6).map(|gap| apart(&sounds, gap, 50.0)).collect();
        let all = each.concat();
        let mean = all.iter().sum::<f64>() / all.len() as f64;
        let nearest: Vec<String> = each.iter().map(|e| format!("{:.1}", least(e))).collect();
        let kinds = draws.iter().map(|d| match d {
            Draw::Of(all) => all.len(),
            Draw::Word(..) => 0,
        });
        let said = format!(
            "{row}: {mean:.1} dB apart; the nearest at 1 to 5 songs {}; {} kinds",
            nearest.join(" "),
            kinds.max().unwrap_or(0)
        );
        println!("{said}");
        if mean < 3.0 || least(&each[0]) < 1.5 || least(&all) < 1.0 {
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
/// it is by itself: every kind of every bass, at both ends of what is drawn of it.
/// (He has not said yet how sharp an edge may be.)
#[test]
fn no_bass_is_brighter_than_the_growl_he_knows() {
    let sung = |word: &str, settings: &str, other: Option<&'static WobblePreset>| {
        let line = line(word, Kind::Bass);
        let page = format!(
            "(song t (bpm 120) (key d minor) (players (v {word} {settings})) (section 1 full (v {line})))"
        );
        let mut song = song("t", &page, shelf).unwrap_or_else(|e| panic!("{word}: {e}"));
        if let Some(preset) = other {
            song.players[0].instrument = Instrument::Sound(Sound::Formant(preset, &OWN));
        }
        top(&render(&score(&song).unwrap().0, 0.0).unwrap())
    };
    let most = sung("smooth-growl", "", None) + 1.0;
    let mut asked = Vec::new();
    for (row, draws) in all() {
        let word = row.replace(' ', "-");
        if instrument(&word).is_none_or(|(_, chair)| chair != Kind::Bass) {
            continue;
        }
        let kinds: Vec<&(&str, Line)> = (draws.iter())
            .filter_map(|d| match d {
                Draw::Of(all) => Some(all.iter()),
                Draw::Word(..) => None,
            })
            .flatten()
            .collect();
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
