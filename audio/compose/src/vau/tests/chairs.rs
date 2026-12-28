//! Who can sit where: nobody is forgotten, and nobody kept out without a reason.

use super::super::chairs::{CHAIRS, KEPT_OUT, rows, who_can};
use super::super::eval::{Eval, Here, Names, Value, World};
use super::super::play::instruments;
use super::super::{WORDS, books};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// What a line of a book writes in song `number`; or why it does not.
fn wrote(line: &str, number: u64) -> Result<String, String> {
    let mut ev = Eval::new(Box::new(books::shelf));
    (ev.book, ev.number) = (7, number);
    let here = Here {
        names: Rc::new(Names::default()),
        world: Rc::new(World::default()),
    };
    ev.learn(WORDS, &here).unwrap();
    let call = super::read("test", line).unwrap();
    match ev.eval(&call[0], &here) {
        Ok(Value::Code(n)) => Ok(n.to_string()),
        Ok(other) => Ok(other.kind().to_owned()),
        Err(f) => Err(f.to_string()),
    }
}

/// How often who is hired by it in 400 songs.
fn hired(line: &str) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for n in 0..400 {
        *out.entry(wrote(line, n).unwrap()).or_default() += 1;
    }
    out
}

#[test]
fn every_instrument_has_a_chair_or_a_reason() {
    // (Some have few notes, a bagpipe ten of them: they have a chair where a book's line
    // is one of theirs.)
    let sat: BTreeSet<&str> = (rows().iter())
        .filter(|r| CHAIRS.iter().any(|c| c.2(r)))
        .map(|r| &*r.name)
        .collect();
    for c in CHAIRS {
        let who: Vec<&str> = (who_can(c, None, (0, 0)).iter())
            .map(|r| &*r.name)
            .collect();
        println!("{}: {} can: {}", c.0, who.len(), who.join(" "));
        assert!(who.len() >= 3, "{}: only {who:?}", c.0);
    }
    let kept: BTreeSet<&str> = KEPT_OUT.iter().map(|k| k.0).collect();
    let all = instruments();
    let forgotten: Vec<&String> = (all.iter())
        .filter(|i| !sat.contains(&***i) && !kept.contains(&***i))
        .collect();
    assert!(
        forgotten.is_empty(),
        "in no chair, and no reason: {forgotten:?}"
    );
    assert_eq!(rows().len(), all.len(), "one that is listed is nobody");
}

#[test]
fn whoever_can_is_hired_and_nobody_without_need_is_not() {
    let anybody = hired("(whoever 'lead)");
    let lead = CHAIRS.iter().find(|c| c.0 == "lead").unwrap();
    let can = (who_can(lead, None, (0, 0)).iter())
        .filter(|r| r.kin != "singers")
        .count();
    assert_eq!(anybody.len(), can, "{anybody:?}");
    let without = hired(r#"(whoever 'lead (except brass oboe "too loud"))"#);
    for who in ["horn", "trumpet", "oboe"] {
        assert!(
            anybody.contains_key(who) && !without.contains_key(who),
            "{who}"
        );
    }
    // Bells may sing, and do not where a book wants each note over.
    let over = hired("(whoever 'lead (let-go))");
    assert!(anybody.contains_key("dark-bell") && !over.contains_key("dark-bell"));
    assert!(over.contains_key("vibes"), "{over:?}");
    let held = hired("(whoever 'bass (lasts))");
    assert!(
        held.contains_key("tuba") && !held.contains_key("glass") && !held.contains_key("grand")
    );
    // Twice as likely, and the others still come.
    let leaning = hired("(whoever 'lead (likelier cello))");
    assert_eq!(leaning.len(), can);
    let (more, was) = (leaning["cello"], anybody["cello"]);
    assert!(more > was && more <= 4 * was, "{more} of 400, and {was}");
    // Real voices in one song of four, and in none that does not ask.
    let sung = |all: &BTreeMap<String, usize>| -> usize {
        let is = |n: &str| rows().iter().any(|r| r.name == n && r.kin == "singers");
        all.iter().filter(|x| is(x.0)).map(|x| x.1).sum()
    };
    assert_eq!(sung(&anybody), 0);
    let some = sung(&hired("(whoever 'singer (singers 1/4))"));
    assert!((70..=130).contains(&some), "{some} of 400");
    // A book's line is asked for in the place of the chair's, as it is written or in
    // another octave.
    let low = hired("(whoever 'lead (reaching 43 60))");
    assert!(
        low.contains_key("trombone") && !anybody.contains_key("trombone"),
        "{low:?}"
    );
    assert!(!low.contains_key("flute"));
    assert!(hired("(whoever 'lead (reaching 43 60 -1 2))").contains_key("flute"));
    // Who has not the part is not asked; and a reason may hang on something.
    assert!(!hired("(whoever 'lead (reaching 48 60))").contains_key("flute"));
    let hangs = |is: &str| {
        hired(&format!(
            r#"(whoever 'lead (except horn (when {is}) "slow"))"#
        ))
    };
    assert!(!hangs("1").contains_key("horn") && hangs("0").contains_key("horn"));
    // How they play here is written with them.
    let so = hired("(whoever 'lead (cello (bow-force 1.4)))");
    assert!(so.contains_key("(cello (bow-force 1.4))") && !so.contains_key("cello"));
}

#[test]
fn a_fence_without_a_reason_is_refused() {
    for (line, why) in [
        ("(whoever 'lead (except horn))", "a reason"),
        ("(whoever 'lead (except horn \"\"))", "a reason"),
        ("(whoever 'lead (except hron \"why\"))", "no instrument"),
        ("(whoever 'throne)", "no chair"),
        ("(whoever 'lead (reaching -5 140))", "nobody can"),
    ] {
        let said = wrote(line, 1).unwrap_err();
        assert!(said.contains(why), "{line}: {said}");
    }
    assert!(wrote("(whoever 'lead (except horn (guess \"why\")))", 1).is_ok());
}

/// The one who was hired with a setting sits in no other chair.
#[test]
fn nobody_is_hired_twice() {
    for n in 0..200 {
        let who = wrote("'(b ,(whoever 'bell) ,(whoever 'bell) ,(whoever 'bell))", n).unwrap();
        let all: Vec<&str> = who.trim_matches(['(', ')']).split(' ').skip(1).collect();
        assert_eq!(all.iter().collect::<BTreeSet<_>>().len(), 3, "{n}: {who}");
    }
}

/// Who a page names itself is in the band too, before the line or after it.
#[test]
fn who_is_written_by_name_is_not_hired_again() {
    let line = "'(players (lead ,(whoever 'lead (likelier cello))) (bows cello (level 3)))";
    for n in 0..300 {
        let page = wrote(line, n).unwrap();
        assert_eq!(page.matches("cello").count(), 1, "{n}: {page}");
    }
    let old = wrote("'(players (bows cello) (voice ,(hire 'horn 'cello)))", 3).unwrap();
    assert!(old.contains("horn"), "{old}");
}

/// Whoever can be hired for a tune can be recorded: a pad and a wobble too.
#[test]
fn whoever_sings_goes_on_tape() {
    for who in ["horn", "pad", "wobble", "guitar"] {
        let page = format!(
            "(phrase hook (tune (1 2) (3 2) (5 2) (4 2)))
             (phrase print (reel 120 0.2 (lead hook)))
             (song t (bpm 120) (key d minor) (players (lead {who}) (deck tape-deck))
               (section 4 full (deck (loop print))))"
        );
        let song = super::super::song("t", &page, |_| None).unwrap();
        let (score, _) =
            super::super::play::score(&song).unwrap_or_else(|e| panic!("{who}: {e:?}"));
        crate::pattern::lower::takes_play(&score).unwrap_or_else(|e| panic!("{who}: {e:?}"));
    }
}

/// A page's word has room over every instrument's own level: the fader ends at 24 dB.
#[test]
fn no_instrument_begins_near_the_end_of_its_fader() {
    use super::super::play::{instrument, own_level};
    let high: Vec<String> = (instruments().iter())
        .map(|n| (n, own_level(instrument(n).unwrap().0)))
        .filter(|x| x.1 > 10.0)
        .map(|(n, db)| format!("{n}: {db:.1} dB of its own"))
        .collect();
    assert!(high.is_empty(), "{high:#?}");
}

/// A chair brings along what it asks of how one plays there, and a book's own word is
/// over it. A long kick is likelier where kicks are far apart, and no short one is out.
#[test]
fn a_drum_chair_asks_for_facts() {
    for (who, _) in hired("(whoever 'dark-kit (tr808 (age 0.7)))") {
        assert!(
            who.contains("(hats-tune -4)") && !who.contains("metal-kit"),
            "{who}"
        );
        let age = if who.contains("tr808") {
            "(age 0.7)"
        } else {
            "(age 0.5)"
        };
        assert!(
            who.contains(age) && who.matches("(age").count() == 1,
            "{who}"
        );
    }
    let marching = hired("(whoever 'marcher)");
    assert!(
        marching.len() == 4 && !marching.contains_key("metal-kit"),
        "{marching:?}"
    );
    let (slow, fast) = (
        hired("(whoever 'gabber (kicks-every 1))"),
        hired("(whoever 'gabber (kicks-every 1/4))"),
    );
    assert!(slow.len() == 7 && fast.len() == 7, "{slow:?} {fast:?}");
    assert!(
        slow["boom-kick"] > 2 * slow["terror-kick"] * 3 / 4,
        "{slow:?}"
    );
    assert!(fast["boom-kick"] < 2 * fast["terror-kick"], "{fast:?}");
}

/// Real voices sing in dungeon synth about as often as they did: in one song of six or
/// seven.
#[test]
fn monks_come_as_often_as_they_did() {
    for style in ["crypt", "procession"] {
        let (mut sung, mut all) = (0, BTreeMap::<String, usize>::new());
        for n in 0..200 {
            let page = super::super::page_as("dungeon synth", style, n).unwrap();
            for tree in super::as_hired(&page) {
                let players = tree.list().unwrap_or_default().iter();
                for p in players.filter(|p| p.head() == Some("players")) {
                    for one in &p.list().unwrap()[1..] {
                        let who = one.list().unwrap()[1].clone();
                        let name = who.word().or(who.head()).unwrap().to_owned();
                        let singer = rows().iter().any(|r| r.name == name && r.kin == "singers");
                        sung += usize::from(singer);
                        *all.entry(format!("{} {name}", one.head().unwrap()))
                            .or_default() += 1;
                    }
                }
            }
        }
        println!("{style}: {sung} of 200 with voices; {all:?}");
        assert!((18..=48).contains(&sung), "{style}: {sung} of 200");
    }
}

/// Whoever is made louder at the source goes on tape as loud as before: as much down as
/// they were brought up, and nobody else moved.
#[test]
fn a_tape_hears_nobody_louder_than_before() {
    use synth::instruments::node::levels::RAISED;
    let taped = |who: &str| -> Vec<(usize, f32)> {
        let page = format!(
            "(phrase hook (tune (1 2) (3 2) (5 2) (4 2)))
             (phrase print (reel 120 0.2 (lead hook)))
             (song t (bpm 120) (key d minor) (players (lead {who}) (deck tape-deck))
               (section 4 full (deck (loop print))))"
        );
        let song = super::super::song("t", &page, |_| None).unwrap();
        let (score, _) =
            super::super::play::score(&song).unwrap_or_else(|e| panic!("{who}: {e:?}"));
        let takes = score.parts().iter().filter_map(|(_, p)| match p {
            crate::pattern::score::Part::Tape { tape, .. } => Some(tape.take.louder.clone()),
            _ => None,
        });
        takes.flatten().collect()
    };
    for (row, db) in RAISED {
        let page_says = match *row {
            "organ" => "pipes".to_owned(),
            "organ pads" => "pipe-pad".to_owned(),
            other => other.replace(' ', "-"),
        };
        let is = taped(&page_says);
        assert!(
            !is.is_empty() && is.iter().all(|x| x.1 == *db),
            "{row}: {is:?}"
        );
    }
    assert!(taped("cello").is_empty() && taped("saw-lead").is_empty());
}

/// `(hired 'kin)` counts how many of a kin are already in the band, so a second chair can
/// stay out with `(when (hired 'kin))`.
#[test]
fn hired_counts_a_kin_and_a_when_fence_uses_it() {
    assert_eq!(wrote("(hired '808s)", 0).unwrap(), "a number");
    assert!(wrote("(hired 'nobody)", 0).is_err());
    let line = r#"'(l ,(hired '808s) ,(whoever 'sub (except synths deep-bass "only 808s")) ,(hired '808s) ,(whoever 'sub (except 808s (when (hired '808s)) "at most one 808")))"#;
    let eights: BTreeSet<&str> = rows()
        .iter()
        .filter(|r| r.kin == "808s")
        .map(|r| &*r.name)
        .collect();
    for n in 0..80 {
        let got = wrote(line, n).unwrap();
        let parts: Vec<&str> = got
            .trim_start_matches("(l ")
            .trim_end_matches(')')
            .split_whitespace()
            .collect();
        assert_eq!(parts[0], "0", "before hiring: {got}");
        assert!(eights.contains(parts[1]), "first should be an 808: {got}");
        assert_eq!(parts[2], "1", "after hiring one 808: {got}");
        assert!(
            !eights.contains(parts[3]),
            "second must not be an 808: {got}"
        );
    }
}

/// Whoever plays notes comes off a tape as loud as a saw lead at the least, on a new one
/// and on a worn one, and nobody is lowered for it. (But for two whose book has them up on
/// its own page: [`synth::instruments::node::levels::LIFTED`] says why.)
#[test]
fn nobody_comes_off_a_tape_under_the_others() {
    use super::super::play::{Instrument, instrument};
    use crate::pattern::{lower::RATE, measure};
    use std::sync::atomic::{AtomicUsize, Ordering};
    const TUNE: &str = "(seq (tune (3 1) (2 1) (1 2)) (tune (4 2) (5 1) (4 1))
        (tune (3 1) (2 1) (1 2)) (tune (4 1) (2 1) (1 2)))";
    let off = |who: &str, worn: f32| -> f32 {
        let page = format!(
            "(phrase theme {TUNE})
             (song t (bpm 118) (key g phrygian) (press 0 0)
               (players (lead {who} (level -8)) (deck tape-deck))
               (section 4 full (deck (loop (reel 118 {worn} (lead (low (free theme))))))))"
        );
        let song = super::super::song("t", &page, |_| None).unwrap();
        let (score, _) = super::super::play::score(&song).unwrap();
        dsp::measure::loudness(&measure::render(&score, 0.5).unwrap(), RATE as f32)
    };
    let plays = |n: &String| {
        let i = instrument(n).unwrap().0;
        matches!(i, Instrument::Sound(_) | Instrument::Brass(_))
            && !["accordion", "master-accordion"].contains(&&**n)
    };
    let all: Vec<(String, f32)> = (instruments().into_iter().filter(plays))
        .zip([0.6, 0.3, 0.85].into_iter().cycle())
        .collect();
    let saw = [0.3, 0.6, 0.85].map(|w| (w, off("saw-lead", w)));
    let (next, wrong) = (AtomicUsize::new(0), std::sync::Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some((who, worn)) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let one = saw.iter().find(|x| x.0 == *worn).unwrap().1;
                    let by = off(who, *worn) - one;
                    println!("{who} at {worn}: {by:+.1} dB");
                    if by < -1.5 {
                        wrong
                            .lock()
                            .unwrap()
                            .push(format!("{who} at {worn}: {by:+.1} dB"));
                    }
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap();
    use synth::instruments::node::levels::{LIFTED, RAISED, of};
    // (A row that is gone or called otherwise takes its figure with it.)
    let known = |x: &&(&str, f32)| x.1 > 0.0 && of(x.0).is_some();
    assert_eq!(LIFTED.iter().filter(known).count(), LIFTED.len());
    assert_eq!(RAISED.iter().filter(known).count(), RAISED.len());
    assert!(all.len() > 100 && wrong.is_empty(), "{wrong:#?}");
}

/// A player's level counts as much on a copy of a copy as on the first tape, and so does
/// who they are: what is off by a dB on one is off by it on all.
#[test]
fn a_level_counts_the_same_on_every_copy() {
    use crate::pattern::score::Part;
    let deck = |who: &str, level: i32, copies: usize| -> f32 {
        let first = "(reel 120 0.3 (lead hook))".to_owned();
        let print = (0..copies).fold(first, |m, _| format!("(dub 0.3 {m})"));
        let page = format!(
            "(phrase hook (tune (1 2) (3 2) (5 2) (4 2))) (phrase print {print})
             (song t (bpm 120) (key d minor)
               (players (lead {who} (level {level})) (deck tape-deck (level 1)))
               (section 4 full (deck (loop print))))"
        );
        let song = super::super::song("t", &page, |_| None).unwrap();
        let (score, _) =
            super::super::play::score(&song).unwrap_or_else(|e| panic!("{who}: {e:?}"));
        let mut tapes = score.parts().iter().filter_map(|(_, p)| match p {
            Part::Tape { out, .. } => Some(out.track.level),
            _ => None,
        });
        tapes.next().unwrap()
    };
    for who in ["oboe", "theremin", "tonewheels", "cello"] {
        let first = deck(who, 4, 0);
        for copies in [1, 3] {
            let is = deck(who, 4, copies);
            assert!(
                (is - first).abs() < 1e-3,
                "{who}, copy {copies}: {is} dB, first {first}"
            );
            let softer = deck(who, -5, copies);
            assert!(
                (is - softer - 9.0).abs() < 1e-3,
                "{who}, copy {copies}: {is}, {softer}"
            );
        }
    }
}

/// Scratch: what a lead has at 700-3200 Hz against a lead guitar.
#[test]
fn diag_lost_behind_the_guitars() {
    use crate::pattern::{lower::RATE, measure};
    use dsp::Part as _;
    const TUNE: &str = "(seq (tune (3 1) (2 1) (1 2)) (tune (4 2) (5 1) (4 1))
        (tune (3 1) (2 1) (1 2)) (tune (4 1) (2 1) (1 2)))";
    let band = |who: &str, key: &str, line: &str| -> f32 {
        let page = format!(
            "(phrase theme {TUNE})
             (song t (bpm 118) (key {key} minor) (press 0 0)
               (players (lead {who} (level 3)))
               (section 4 full (lead {line})))"
        );
        let song = super::super::song("t", &page, |_| None).unwrap();
        let (score, _) = super::super::play::score(&song).unwrap();
        let x = measure::render(&score, 0.5).unwrap();
        let mono: Vec<f32> = x.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
        let r = RATE as f32;
        let (mut hp, mut lp) = (
            [dsp::Biquad::highpass(r, 700.0, 0.54), dsp::Biquad::highpass(r, 700.0, 1.31)],
            [dsp::Biquad::lowpass(r, 3200.0, 0.54), dsp::Biquad::lowpass(r, 3200.0, 1.31)],
        );
        let y: Vec<f32> = mono
            .iter()
            .map(|v| {
                let v = hp.iter_mut().fold(*v, |v, f| f.run(v));
                lp.iter_mut().fold(v, |v, f| f.run(v))
            })
            .collect();
        dsp::measure::amp_db(dsp::measure::rms(&y))
    };
    for key in ["d", "g"] {
        for line in ["(free theme)", "(high (free theme))"] {
            let guitar = band("lead-guitar", key, line);
            for who in ["picked-lead", "violin", "kora", "koto", "kanun", "tambura", "vibes", "clean-keys", "music-box"] {
                println!("LOST {key} {line} {who}: {:+.1} dB", band(who, key, line) - guitar);
            }
        }
    }
    panic!("printed");
}
