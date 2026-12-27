//! Tape cut in its text: what each edit of `songs/splicing.vau` writes, and
//! that what is written is what is heard.

use super::super::books::shelf;
use super::super::music::{Event, What};
use super::super::play::Song;
use super::super::read::read;
use super::super::tape::heads;
use super::super::{Beat, Piece, Sound, piece_of, song};

/// Songs of the world about one break.
const SONGS: std::ops::Range<u64> = 84_000..84_016;

const PAGE: &str = "(use \"rewriting\") (use \"splicing\")
(phrase amen (reel 150 0.3 (grid (kick \"X---------------\") (snare \"----X-------X---\"))))
(phrase rush (reel 150 0.3 (grid (kick \"XXXXXXXXXXXXXXXX\"))))
(phrase first-break (spliced amen (bar 1 2 3 4) (bar 1 2 3 4)))
(phrase break first-break)
(phrase theme (tune (1 1) (2 1) (3 1) (4 1) (5 4)))
(phrase singing (spliced theme (bar 1 2 3 4) (bar 1 2 3 4)))
(phrase rule (then (cut-half 2 (roll 2 1 0))))";

fn played(meter: &str, sections: &str) -> Song {
    let text = format!(
        "{PAGE} (song t (bpm 150) (key c major) (meter {meter}) \
         (players (drums tight-kit) (lead cello)) {sections})"
    );
    song("page", &text, shelf).unwrap_or_else(|e| panic!("{e}"))
}

/// What a phrase has become after these edits, as it is written.
fn became(meter: &str, phrase: &str, edits: &str) -> String {
    let lines = format!("(section 2 full (rewrite {phrase} {edits}) (drums (loop break)))");
    let text = format!(
        "{PAGE} (song t (bpm 150) (key c major) (meter {meter}) \
         (players (drums tight-kit) (lead cello)) {lines})"
    );
    let (_, told) = super::super::told("page", &text, shelf, false).unwrap();
    (told.iter())
        .filter_map(|t| t.wrote.as_ref())
        .find(|(said, _)| said.starts_with("(rewrite "))
        .map(|(_, wrote)| wrote.to_string())
        .unwrap()
}

/// The sixteenth of its tape each beat of the drums begins on.
fn cues(s: &Song) -> Vec<Option<i64>> {
    let beats = (s.music.len.0.to_f64() * 4.0) as usize;
    (0..beats)
        .map(|b| {
            s.music.events.iter().find_map(|e| match &e.what {
                What::Read(r) if (e.at.to_f64() - b as f64 / 4.0).abs() < 1e-9 => Some(r.cue % 16),
                _ => None,
            })
        })
        .collect()
}

#[test]
fn an_edit_writes_what_it_does_to_the_beat_it_does_it_to() {
    for (edit, wrote) in [
        (
            "(cut-half 1 (roll 2 1 0))",
            "(bar 1 2 (roll 2 1 0 3) (roll 2 1 0 4)) (bar 1 2 3 4)",
        ),
        // (Cut again, it is the tape's own beat that is cut.)
        (
            "(cut-half 2 backwards) (cut-half 2 (again 1/8))",
            "(bar 1 2 3 4) (bar 1 2 (again 1/8 3) (again 1/8 4))",
        ),
        (
            "(let-in rush 2)",
            "(bar 1 2 3 4) (bar 1 2 (from rush 3) (from rush 4))",
        ),
        // (What is so already is done to the next.)
        (
            "(let-in rush 2) (let-in rush 2)",
            "(bar 1 2 (from rush 3) (from rush 4)) (bar 1 2 (from rush 3) (from rush 4))",
        ),
        // (A half that is one gesture; and cut in its turn.)
        (
            "(stairs-at 1 staircase)",
            "(bar 1 2 (half staircase)) (bar 1 2 3 4)",
        ),
        (
            "(stairs-at 1 staircase) (cut-half 1 backwards)",
            "(bar 1 2 (backwards 3) (backwards 4)) (bar 1 2 3 4)",
        ),
        // (What was whole is cut, and what was cut is whole.)
        (
            "(cut-half 2 backwards) along",
            "(bar 1 2 (backwards 3) (backwards 4)) (bar 1 2 3 4)",
        ),
        (
            "rule",
            "(bar 1 2 3 4) (bar 1 2 (roll 2 1 0 3) (roll 2 1 0 4))",
        ),
    ] {
        assert_eq!(
            became("1", "break", edit),
            format!("(spliced amen {wrote})"),
            "{edit}"
        );
    }
    // (A copy is a tape nobody has cut, and need not say its bars.)
    let copy = became("1", "break", "(cut-half 1 backwards) (dubbed 0.6)");
    assert_eq!(
        copy,
        "(spliced (dub 0.6 (spliced amen (bar 1 2 (backwards 3) (backwards 4)) (bar 1 2 3 4))))"
    );
    // (There is no fourth beat in three: the second and the third are cut.)
    let three = became("3/4", "break", "(cut-half 1 backwards)");
    assert_eq!(
        three,
        "(spliced amen (bar 1 (backwards 2) (backwards 3) 4) (bar 1 2 3 4))"
    );
}

#[test]
fn what_is_written_is_what_is_heard() {
    let s = played(
        "1",
        "(section 2 full (drums (loop break)))
         (section 2 full (rewrite break along (stairs-at 1 backwards)) (drums (loop break)))
         (section 2 full (drums (loop break)))
         (section 2 full (drums (loop first-break)))",
    );
    let c = cues(&s);
    let whole = [0, 4, 8, 12, 0, 4, 8, 12].map(Some);
    assert_eq!(c[..8], whole);
    // (Backwards it begins at its end.)
    let cut = c[8..16].to_vec();
    assert_eq!(cut[..2], whole[..2]);
    assert_ne!(cut[2..4], whole[2..4]);
    assert_eq!(cut[4..], whole[4..]);
    // (And it is so still; the first break is as it was.)
    assert_eq!(c[16..24], cut);
    assert_eq!(c[24..], whole);
}

/// A tune spliced and not yet cut is the tune: no note of it is struck again
/// at a beat it is held over. Cut, its beats change places as a drum's do.
#[test]
fn a_tune_is_cut_as_a_drum_is() {
    let notes = |s: &Song, from: f64| -> Vec<(f64, f64, f32)> {
        (s.music.events.iter())
            .filter(|e| (from..from + 2.0).contains(&e.at.to_f64()))
            .filter_map(|e| match e.what {
                What::Note { pitch, .. } => {
                    Some((4.0 * (e.at.to_f64() - from), 4.0 * e.len.to_f64(), pitch))
                }
                _ => None,
            })
            .collect()
    };
    let s = played(
        "1",
        "(section 2 full (lead (loop theme)))
         (section 2 full (lead (loop singing)))
         (section 2 full (rewrite singing (cut-half 1 (roll 2 1 0))) (lead (loop singing)))",
    );
    assert_eq!(notes(&s, 0.0), notes(&s, 2.0));
    let pitches: Vec<f32> = notes(&s, 4.0).iter().map(|n| n.2).collect();
    assert_eq!(pitches, [60.0, 62.0, 64.0, 64.0, 65.0, 65.0, 67.0]);
}

#[test]
fn two_tapes_take_turns_by_two_bars() {
    let s = played(
        "1",
        "(section 8 full (rewrite break (let-in rush 1) (let-in rush 2))
           (drums (by-turns first-break break)))",
    );
    let on = |bar: i64| -> std::collections::BTreeSet<String> {
        (s.music.events.iter())
            .filter(|e| e.at.to_f64() >= bar as f64 + 0.5 && e.at.to_f64() < bar as f64 + 1.0)
            .filter_map(|e| match &e.what {
                What::Read(r) => Some(r.reel.name.to_string()),
                _ => None,
            })
            .collect()
    };
    for bar in 0..8 {
        assert_eq!(on(bar) == on(0), bar / 2 % 2 == 0, "bar {}", bar + 1);
    }
}

// ---- The world about one break ----

/// A song of it: what the radio would play, and its music.
fn mashcore(n: u64) -> (Piece, Song) {
    let p = super::super::styled("breakcore", "mashcore", n).unwrap_or_else(|e| panic!("{e}"));
    let s = song("page", &p.page, shelf).unwrap_or_else(|e| panic!("{n}: {e}"));
    (p, s)
}

/// Its sections: role, heat, from and to (bars of four beats).
fn sections(s: &Song) -> Vec<(String, f32, f64, f64)> {
    (s.music.events.iter())
        .filter_map(|e| match &e.what {
            What::Section { role, heat, .. } => {
                let at = e.at.to_f64();
                Some((role.to_string(), *heat, at, at + e.len.to_f64()))
            }
            _ => None,
        })
        .collect()
}

/// Which bars of what a break has become are the tape's own, uncut.
fn whole(break_: &str) -> Vec<bool> {
    let trees = read("t", break_).unwrap();
    let bars = trees[0].list().unwrap().iter().skip(2);
    bars.map(|b| b.to_string() == "(bar 1 2 3 4)").collect()
}

#[test]
fn a_drop_starts_from_what_the_last_one_left() {
    for n in SONGS {
        let (p, s) = mashcore(n);
        let became: Vec<(f64, &str, Vec<bool>)> = (p.steps.iter())
            .filter(|s| s.said.starts_with("(rewrite break "))
            .map(|s| (s.from, s.said.as_str(), whole(&s.wrote)))
            .collect();
        assert!(became.len() >= 6, "{n}: {}", became.len());
        let mut seen = [[false; 2]; 4];
        for (k, (from, said, bars)) in became.iter().enumerate() {
            // Two bars of four are the tape's own, on whatever tape that is;
            for four in bars.chunks(4) {
                let whole = four.iter().filter(|w| **w).count();
                assert!(whole >= 2, "{n} bar {from}: {said} leaves {whole}");
            }
            // and no cut is undone, but as all of them move on together or
            // are copied.
            let cut = |b: &[bool]| b.iter().filter(|w| !**w).count();
            let kept = said.contains("(slowed") || k == 0 || cut(bars) >= cut(&became[k - 1].2);
            assert!(kept, "{n} bar {from}: {said}");
            for (i, w) in bars.iter().enumerate() {
                seen[i % 4][usize::from(*w)] = true;
            }
        }
        // No bar of it is the one that never changes.
        assert_eq!(seen, [[true; 2]; 4], "{n}");
        // Every edit writes something else, and few fall on one bar.
        let mut at: std::collections::BTreeMap<i64, usize> = Default::default();
        let mut now: std::collections::BTreeMap<&str, &str> = Default::default();
        for s in p.steps.iter().filter(|s| s.said.starts_with("(rewrite ")) {
            let what = s.said.split(' ').nth(1).unwrap();
            let was = now.insert(what, &s.wrote);
            assert_ne!(was, Some(&*s.wrote), "{n}: {}", s.said);
            // (What scene it is now is not an edit in it.)
            if read("edit", &s.wrote).unwrap()[0].head() != Some("section") {
                *at.entry((s.from * 16.0).round() as i64).or_default() += 1;
            }
        }
        assert!(at.values().all(|k| *k <= 2), "{n}: {at:?}");
        // The tune is cut by the same rule, goes away, and is home at last.
        let of = |what: &str| p.versions.iter().filter(|v| v.phrase == what).count();
        assert!(of("singing") >= 2 && of("theme") >= 3, "{n}");
        // Something is rewritten to the end.
        for role in ["full", "close"] {
            let all = sections(&s);
            let x = all.iter().rfind(|x| x.0 == role).unwrap();
            let own = |v: &crate::vau::Version| (x.2..x.3).contains(&v.from);
            assert!(p.versions.iter().any(own), "{n}: {role}");
        }
        // Nothing is said a second way in advance.
        assert!(!p.page.contains("(phrase other-"), "{n}");
    }
}

/// The quiet places are not one another: what is begun in each.
#[test]
fn no_two_quiet_places_are_alike() {
    for n in SONGS {
        let (p, s) = mashcore(n);
        let mut said = std::collections::BTreeSet::new();
        for x in sections(&s).iter().filter(|x| x.0 == "still") {
            let own: Vec<String> = (p.beats.iter())
                .filter(|b| (x.2 - 1e-6..x.3 - 1e-6).contains(&b.at) && b.who != "bass")
                .map(|b| format!("{:.2} {} {:?}", b.at - x.2, b.who, b.what))
                .collect();
            assert!(said.insert(own), "{n} bar {}: heard before", x.2);
        }
    }
}

/// In the finale's second half the drums play the first break whole, a head
/// that runs over it from its first sixteenth on; and a tape-deck what it has
/// become.
#[test]
fn the_first_break_comes_back_whole_over_what_it_has_become() {
    for n in SONGS {
        let (_, s) = mashcore(n);
        let all = sections(&s);
        let last = all.iter().rfind(|x| x.0 == "full").unwrap();
        let strokes = |who: &str, from: f64, bars: f64| -> Vec<(i64, i64)> {
            let own = (s.music.events.iter()).filter(|e| e.part.as_deref() == Some(who));
            let bars = bars * s.meter.to_f64();
            own.filter(|e| (from - 1e-9..from + bars - 1e-9).contains(&e.at.to_f64()))
                .filter_map(|e| match &e.what {
                    What::Read(r) => Some((((e.at.to_f64() - from) * 16.0).round() as i64, r.cue)),
                    _ => None,
                })
                .collect()
        };
        // (Of a bar cut short the tape's last sixteenths are not heard.)
        let kept = (16.0 * s.meter.to_f64()).round() as i64;
        let whole: Vec<(i64, i64)> = (0..4)
            .flat_map(|bar| (0..kept).map(move |k| (kept * bar + k, 16 * bar + k)))
            .collect();
        assert_eq!(strokes("drums", last.2, 4.0), whole, "{n}");
        let became = strokes("deck", last.2, 8.0);
        assert!(!became.is_empty(), "{n}");
        assert_ne!(became, strokes("drums", last.2, 8.0), "{n}");
    }
}

/// What the ten worlds are held to.
#[test]
fn a_song_about_one_break_keeps_what_the_others_keep() {
    for n in SONGS {
        let (p, s) = mashcore(n);
        let all = sections(&s);
        let bar = 240.0 / f64::from(s.bpm);
        let secs = s.music.len.0.to_f64() * bar;
        assert!((90.0..=225.0).contains(&secs), "{n}: {secs:.0} s");
        // The finale is the hottest, and nobody waits long for a drop.
        let hot: Vec<_> = all.iter().filter(|x| x.0 == "full").collect();
        let last = hot.last().unwrap();
        assert!(all.iter().all(|x| x.1 <= last.1), "{n}");
        for w in hot.windows(2) {
            let wait = (w[1].2 - w[0].3) * bar;
            assert!(wait <= 32.0, "{n}: {wait:.0} s without a drop");
        }
        for x in &hot {
            // It lands with a kick, on a low note.
            let on = |b: &&Beat| (b.at - x.2).abs() < 0.04;
            let kick = p.beats.iter().filter(on).any(|b| b.what == Sound::Kick);
            let low = (p.beats.iter().filter(on))
                .any(|b| matches!(b.what, Sound::Note(m) if m < 48.0 && b.who == "bass"));
            assert!(kick && low, "{n} bar {}: {kick} {low}", x.2);
            // Its drums play to its last bar.
            let own = |b: &&Beat| b.who == "drums" && b.at >= x.3 - s.meter.to_f64() - 1e-6;
            assert!(p.beats.iter().filter(own).any(|b| b.at < x.3), "{n}");
        }
    }
}

/// No stroke is struck so often in so little time that it is a tone, but one
/// tuned to the key's own root (in every world that cuts its break in its text).
#[test]
fn no_cut_of_the_break_buzzes() {
    for (world, n) in worlds(&SONGS) {
        let (_, s) = played_in(world, n);
        let root = 41.2034 * 2f64.powf(f64::from((s.key - 4).rem_euclid(12)) / 12.0);
        for who in ["drums", "deck"] {
            let reads: Vec<Event> = (s.music.events.iter())
                .filter(|e| e.part.as_deref() == Some(who))
                .cloned()
                .collect();
            let all = heads(&reads).unwrap();
            let mut run = 0;
            for w in all.windows(2) {
                let ((at, len, a), (next, more, b)) = (&w[0], &w[1]);
                let again = at.plus(*len).unwrap() == *next
                    && a.cue == b.cue
                    && a.reel.name == b.reel.name
                    && a.start(*len).unwrap() == b.start(*more).unwrap();
                let ms = more.to_f64() * 240_000.0 / f64::from(s.bpm);
                let tuned = (0..4).any(|o| {
                    let hz = root * 2f64.powi(o);
                    (1200.0 * (1000.0 / ms / hz).log2()).abs() < 60.0
                });
                run = if again && ms < 40.0 && !tuned {
                    run + 1
                } else {
                    0
                };
                assert!(
                    run < 3,
                    "{world} {n} {who} bar {:.2}: {ms:.0} ms",
                    at.to_f64()
                );
            }
        }
    }
}

/// The worlds that write themselves, each with these numbers.
fn worlds(numbers: &std::ops::Range<u64>) -> Vec<(&'static str, u64)> {
    (["mashcore", "metal", "dark", "witch"].iter())
        .flat_map(|w| numbers.clone().map(|n| (*w, n)))
        .collect()
}

/// A song of that world: what the radio would play, and its music.
fn played_in(world: &str, n: u64) -> (Piece, Song) {
    let p = super::super::styled("breakcore", world, n).unwrap_or_else(|e| panic!("{e}"));
    let s = song("page", &p.page, shelf).unwrap_or_else(|e| panic!("{world} {n}: {e}"));
    (p, s)
}

/// No song goes up the same way twice: what the drums strike in its rises is
/// never the same. Nor do more than a third of a world's songs share a way up.
#[test]
fn no_two_ways_up_are_one_and_none_is_everybodys() {
    let mut twice = Vec::new();
    let mut all: std::collections::BTreeMap<&str, std::collections::BTreeMap<String, usize>> =
        Default::default();
    for (world, n) in worlds(&(84_000..84_040)) {
        let (p, s) = played_in(world, n);
        let mut own = std::collections::BTreeSet::new();
        for x in sections(&s).iter().filter(|x| x.0 == "rise") {
            let up: Vec<String> = (p.beats.iter())
                .filter(|b| b.who == "drums" && (x.2 - 1e-6..x.3 - 1e-6).contains(&b.at))
                .map(|b| format!("{:.3} {:?}", b.at - x.2, b.what))
                .collect();
            if up.is_empty() {
                continue;
            }
            let up = up.join(" ");
            if !own.insert(up.clone()) {
                twice.push(format!("{world} {n} bar {}", x.2));
            }
            *all.entry(world).or_default().entry(up).or_default() += 1;
        }
    }
    assert!(twice.is_empty(), "{twice:?}");
    for (world, ways) in all {
        let (most, n) = (*ways.values().max().unwrap(), ways.values().sum::<usize>());
        assert!(most * 100 <= 35 * n, "{world}: {most} of {n}");
    }
}

/// No edit is without effect: each makes another text of its phrase.
#[test]
fn no_edit_writes_what_was_there() {
    let (mut idle, mut edits) = (Vec::new(), 0);
    let mashcore = (84_000..84_040).map(|n| ("mashcore", n));
    let metal = (93_800..93_840).map(|n| ("metal", n));
    let dark = (93_900..93_940).map(|n| ("dark", n));
    let witch = (94_000..94_040).map(|n| ("witch", n));
    for (world, n) in mashcore.chain(metal).chain(dark).chain(witch) {
        let p = super::super::styled("breakcore", world, n).unwrap();
        // (Three times: away, home again, and let go of. A tune that has been
        // nowhere cannot come home.)
        let tunes = p.versions.iter().filter(|v| v.phrase == "theme").count();
        assert!(tunes >= 3, "{world} {n}: the tune goes nowhere");
        let mut now: std::collections::BTreeMap<&str, String> = Default::default();
        for v in &p.versions {
            edits += 1;
            let text = read("version", &v.text).unwrap().remove(0).to_string();
            if now.insert(&v.phrase, text.clone()) == Some(text) {
                idle.push(format!("{world} {n} bar {}: {}", v.from, v.said));
            }
        }
    }
    assert!(idle.is_empty(), "{} of {edits}: {idle:#?}", idle.len());
}

/// Nor does the break ever become again what it once was.
#[test]
fn a_break_is_never_what_it_has_been() {
    let mut again = Vec::new();
    for n in 93_040..93_080 {
        let p = super::super::styled("breakcore", "mashcore", n).unwrap();
        let mut been = std::collections::BTreeSet::new();
        for v in p.versions.iter().filter(|v| v.phrase == "break") {
            let text = read("version", &v.text).unwrap().remove(0).to_string();
            if !been.insert(text) {
                again.push(format!("{n} bar {}: {}", v.from, v.said));
            }
        }
        assert!(been.len() >= 6, "{n}: {}", been.len());
    }
    assert!(again.is_empty(), "{again:#?}");
}

/// The call that opens there, to its closing bracket.
fn call_at(page: &str, from: usize) -> &str {
    let mut deep = 0;
    let len = page[from..].find(|c| {
        deep += i32::from(c == '(') - i32::from(c == ')');
        deep == 0
    });
    &page[from..=from + len.unwrap()]
}

/// The tune is heard as it is written: its chords are written from it, and
/// nothing in it has to move to agree with them.
#[test]
fn the_tune_is_heard_as_it_is_written() {
    let sung = |page: &str| -> Vec<(f64, f32)> {
        let s = super::super::as_written("page", page, shelf).unwrap_or_else(|e| panic!("{e}"));
        let mut all: Vec<_> = (s.music.events.iter())
            .filter(|e| e.part.as_deref() == Some("lead"))
            .filter_map(|e| match e.what {
                What::Note { pitch, .. } => Some((e.at.to_f64(), pitch)),
                _ => None,
            })
            .collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        all
    };
    let (mut notes, mut moved) = (0, 0);
    for n in SONGS {
        let page = super::super::page_as("breakcore", "mashcore", n).unwrap();
        let free = (page.replace("(loop (free singing))", "(loop singing)"))
            .replace("(loop (free theme))", "(loop theme)");
        assert_ne!(page, free);
        let (is, was) = (sung(&page), sung(&free));
        assert_eq!(is.len(), was.len(), "{n}");
        notes += is.len();
        let other = is.iter().zip(&was).filter(|(a, b)| a != b).count();
        if other * 20 > is.len() {
            println!("{n}: {other} of {}", is.len());
        }
        moved += other;
    }
    println!("{moved} of {notes} notes are moved");
    assert!(moved * 50 <= notes, "{moved} of {notes} notes are moved");
}

// ---- Metal: the riff is wherever the feet are ----

fn metal(n: u64) -> (Piece, Song) {
    let p = super::super::styled("breakcore", "metal", n).unwrap_or_else(|e| panic!("{e}"));
    let s = song("page", &p.page, shelf).unwrap_or_else(|e| panic!("{n}: {e}"));
    (p, s)
}

/// The sixteenths on which somebody strikes, from one bar to another.
fn struck(p: &Piece, who: &str, from: f64, to: f64) -> std::collections::BTreeSet<i64> {
    (p.beats.iter())
        .filter(|b| b.who == who && (from - 1e-6..to - 1e-6).contains(&b.at))
        .filter(|b| who != "drums" || b.what == Sound::Kick)
        .map(|b| ((b.at - from) * 16.0 + 0.2).floor() as i64)
        .collect()
}

#[test]
fn a_metal_wall_strikes_with_the_feet() {
    let (mut hard, mut off) = (0, Vec::new());
    for n in SONGS {
        let (p, s) = metal(n);
        for x in sections(&s).iter().filter(|x| x.0 == "full") {
            hard += 1;
            let feet = struck(&p, "drums", x.2, x.3);
            for who in ["guitars", "twin", "bass"] {
                let own = struck(&p, who, x.2, x.3);
                let stray = own.difference(&feet).count();
                if own.is_empty() || stray * 20 > own.len() {
                    off.push(format!("{n} bar {}: {who} {stray} of {}", x.2, own.len()));
                }
            }
        }
    }
    assert!(hard >= 60 && off.is_empty(), "{hard}: {off:#?}");
}

/// How often the guitars strike in each bar, from one bar to another.
fn wall(p: &Piece, from: f64, to: f64, meter: f64) -> Vec<usize> {
    (0..((to - from) / meter).round() as usize)
        .map(|k| {
            let at = from + k as f64 * meter;
            struck(p, "guitars", at, at + meter).len()
        })
        .collect()
}

/// Whether a riff of two bars grows back, by its strokes in each bar. In eight
/// bars every time round is thicker than the one before. In four it is thicker
/// by the bar, and its two bars are not alike: each is held against the same one
/// the time before, none is thinner and one or both are thicker. At the end there
/// is twice as much as there was, or more.
fn grows(up: &[usize]) -> bool {
    let rounds: Vec<&[usize]> = up.chunks(2).collect();
    let all = |r: &[usize]| r.iter().sum::<usize>();
    let rises = rounds.windows(2).all(|w| {
        let falls = w[0].iter().zip(w[1]).any(|(was, is)| is < was);
        all(w[1]) > all(w[0]) && !(up.len() == 4 && falls)
    });
    rounds.len() > 1 && rises && all(rounds[rounds.len() - 1]) >= 2 * all(rounds[0])
}

#[test]
fn a_regrowth_is_told_from_none() {
    for up in [&[3, 4, 9, 8][..], &[2, 4, 4, 8], &[2, 2, 4, 4, 6, 6, 8, 8]] {
        assert!(grows(up), "{up:?}");
    }
    for up in [
        &[2, 2, 2, 2][..],
        // (A bar thinner than it was; not twice as much.)
        &[4, 2, 3, 12],
        &[4, 4, 5, 6],
        // (In eight bars no time round may stand still.)
        &[2, 2, 4, 4, 4, 4, 8, 8],
    ] {
        assert!(!grows(up), "{up:?}");
    }
}

/// The breakdown is heard: cells of the riff fall silent till the wall strikes
/// half as often and less, once in a bar at last; and it grows as thick again.
#[test]
fn a_metal_riff_falls_silent_and_grows_back() {
    let mean = |v: &[usize]| v.iter().sum::<usize>() as f64 / v.len() as f64;
    let mut wrong = Vec::new();
    for n in 93_800..93_840 {
        let (p, s) = metal(n);
        let (all, meter) = (sections(&s), s.meter.to_f64());
        let falls: Vec<usize> = (0..all.len() - 1)
            .filter(|k| all[*k].0 == "full" && all[k + 1].0 == "rise")
            .collect();
        assert_eq!(falls.len(), 1, "{n}");
        let (down, up) = (&all[falls[0]], &all[falls[0] + 1]);
        let (down, up) = (wall(&p, down.2, down.3, meter), wall(&p, up.2, up.3, meter));
        let steps: Vec<f64> = down.chunks(4).map(mean).collect();
        let falling = steps.windows(2).all(|w| w[1] < w[0]) && steps[3] <= 1.0;
        let back = mean(&up[up.len() - up.len() / 4..]) >= steps[0];
        if !falling || !grows(&up) || !back || steps[3] * 2.0 > steps[0] {
            wrong.push(format!("{n}: {down:?} {up:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Twice in a song the drums are gone and somebody holds a chord. (So its scenes are
/// written. What joins two of them may leave the drums two beats of it, or bring them
/// in, and no sooner than a bar before the next.)
fn metal_breathes_twice(page: &str) -> Result<(), String> {
    let of = |page: String| piece_of("breakcore", 0, page).unwrap();
    let (seamed, plain) = (of(page.to_owned()), of(super::seams::without(page, None).0));
    let s = song("page", &plain.page, shelf).unwrap();
    let plays = |p: &Piece, who: &str, from: f64, to: f64| {
        (p.beats.iter()).any(|b| b.who == who && (from - 1e-6..to - 1e-6).contains(&b.at))
    };
    let all = sections(&s);
    let breaths: Vec<_> = (all.iter())
        .filter(|x| x.0 == "still" && !plays(&plain, "drums", x.2, x.3))
        .filter(|x| plays(&plain, "held", x.2, x.3))
        .collect();
    if breaths.len() != 2 {
        return Err(format!("{} breaths", breaths.len()));
    }
    let bar = s.meter.to_f64();
    let drummed = |x: &&&(String, f32, f64, f64)| {
        plays(&seamed, "drums", x.2 + bar / 2.0 + 0.03, x.3 - bar - 0.03)
    };
    match breaths.iter().find(drummed) {
        Some(x) => Err(format!("the drums are back too soon after {}", x.2)),
        None => Ok(()),
    }
}

/// And it ends at home, the lead and the lowest there is.
#[test]
fn metal_breathes_twice_and_comes_home() {
    let (mut wrong, mut planted) = (Vec::new(), 0);
    // (And five in locrian, whose own fifth is none.)
    let locrian = [93_042, 93_049, 93_052, 93_055, 93_063];
    for n in (93_800..93_840).chain(locrian) {
        let (p, s) = metal(n);
        let all = sections(&s);
        if let Err(why) = metal_breathes_twice(&p.page) {
            wrong.push(format!("{n}: {why}"));
        }
        // (Planted: they come in two bars before.)
        let comes = |k: usize| {
            let seam = super::seams::seam_before(&p.page, k).unwrap_or_default();
            all[k - 1].0 == "still" && seam.contains("(closing-in 4 drums")
        };
        let stills = all.iter().filter(|x| x.0 == "still").count();
        if stills == 2 && (1..all.len()).any(comes) {
            let soon = p.page.replace("(closing-in 4 drums", "(closing-in 8 drums");
            let said = metal_breathes_twice(&soon);
            assert!(said.is_err_and(|e| e.contains("too soon")), "{n}");
            planted += 1;
        }
        let end = all.last().unwrap().3;
        let last = |who: &str| {
            (p.beats.iter().rev())
                .filter(|b| b.who == who && b.at >= end - s.meter.to_f64() - 1e-6)
                .find_map(|b| match b.what {
                    Sound::Note(m) => Some((m.round() as i32 - s.key).rem_euclid(12)),
                    _ => None,
                })
        };
        // The wall ends on the root and its true fifth, and nothing else.
        for x in (p.beats.iter()).filter(|b| b.at >= end - s.meter.to_f64() - 1e-6) {
            if let ("guitars" | "twin", Sound::Note(m)) = (x.who.as_str(), x.what)
                && !matches!((m.round() as i32 - s.key).rem_euclid(12), 0 | 7)
            {
                wrong.push(format!("{n}: {} ends with {m}", x.who));
            }
        }
        for who in ["lead", "bass"] {
            if last(who).is_some_and(|x| x != 0) || last("lead").is_none() {
                wrong.push(format!("{n}: {who} ends on {:?}", last(who)));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(planted > 5, "{planted}");
}

/// Mashcore does not wait: the gabber kick is in its first drop, twenty
/// seconds in; it is still for eight bars twice at least, the first time before
/// fifty, and each falls straight back into a drop; and somebody plays over the
/// break in every drop.
#[test]
fn mashcore_is_impatient() {
    let mut late = Vec::new();
    for n in 95_100..95_140 {
        let (p, s) = mashcore(n);
        let bar = 240.0 / f64::from(s.bpm);
        let all = sections(&s);
        let in_it = |who: &str, x: &(String, f32, f64, f64)| {
            (p.beats.iter()).any(|b| b.who == who && (x.2 - 1e-6..x.3 - 1e-6).contains(&b.at))
        };
        let first = all.iter().find(|x| x.0 == "full").unwrap();
        if first.2 * bar > 20.0 || !in_it("kick", first) {
            late.push(format!("{n}: first drop at {:.1} s", first.2 * bar));
        }
        let fall: Vec<f64> = (all.windows(2))
            .filter(|w| w[0].0 == "still" && w[1].0 == "full")
            .filter(|w| w[0].3 - w[0].2 >= 8.0 * s.meter.to_f64() - 1e-6)
            .map(|w| w[0].2 * bar)
            .collect();
        if fall.len() < 2 || fall[0] > 50.0 {
            late.push(format!("{n}: stills at {fall:.0?} s"));
        }
        for x in all.iter().filter(|x| x.0 == "full") {
            if !in_it("drums", x) || !(in_it("keys", x) || in_it("lead", x)) {
                late.push(format!("{n} bar {}: no break, or nobody over it", x.2));
            }
        }
    }
    assert!(late.is_empty(), "{late:#?}");
}

/// Under the wall is a chopped break and no plain backbeat: four snares in a
/// bar and more, and nine kicks, in half the bars of all drops but the breakdown.
#[test]
fn metal_is_chopped_under_the_wall() {
    let (mut hands, mut feet) = (Vec::new(), Vec::new());
    for n in SONGS {
        let (p, s) = metal(n);
        let meter = s.meter.to_f64();
        let all = sections(&s);
        for (k, x) in all.iter().enumerate().filter(|(_, x)| x.0 == "full") {
            if all.get(k + 1).is_some_and(|next| next.0 == "rise") {
                continue;
            }
            for bar in 0..((x.3 - x.2) / meter).round() as usize {
                let from = x.2 + bar as f64 * meter - 1e-6;
                let count = |what: &Sound| {
                    (p.beats.iter())
                        .filter(|b| b.who == "drums" && b.what == *what)
                        .filter(|b| (from..from + meter).contains(&b.at))
                        .count()
                };
                hands.push(count(&Sound::Snare));
                feet.push(count(&Sound::Kick));
            }
        }
    }
    hands.sort_unstable();
    feet.sort_unstable();
    let (few, half) = (hands[hands.len() / 2], feet[feet.len() / 2]);
    assert!(few >= 4 && half >= 9, "snares {few}, kicks {half}");
}

/// How the four bars of its tune are built, `abac` or `aaab`: metal has five
/// ways and more, and no more than a third of its songs have the same.
#[test]
fn metal_tunes_are_built_in_many_ways() {
    let mut ways: std::collections::BTreeMap<String, usize> = Default::default();
    for n in 93_800..93_840 {
        let page = super::super::page_as("breakcore", "metal", n).unwrap();
        let from = page.find("(phrase motif ").unwrap();
        let said = read("motif", call_at(&page, from)).unwrap().remove(0);
        let tune = said.list().unwrap()[2].clone();
        let mut bars: Vec<String> = Vec::new();
        let mut built = String::new();
        for b in tune.list().unwrap().iter().skip(1) {
            let b = b.to_string();
            let k = bars.iter().position(|x| *x == b).unwrap_or_else(|| {
                bars.push(b);
                bars.len() - 1
            });
            built.push((b'a' + k as u8) as char);
        }
        assert_eq!(built.len(), 4, "{n}: {built}");
        *ways.entry(built).or_default() += 1;
    }
    assert!(
        ways.len() >= 5 && ways.values().all(|k| *k * 3 <= 40),
        "{ways:?}"
    );
}

/// Metal says it once: its first drop comes within half a minute or so, a song
/// is over in less than three, and after the breakdown there are two full scenes
/// at most before it closes.
#[test]
fn metal_does_not_outstay() {
    let mut wrong = Vec::new();
    for n in 93_800..93_840 {
        let (_, s) = metal(n);
        let all = sections(&s);
        let secs = all.last().unwrap().3 * 240.0 / f64::from(s.bpm);
        if !(125.0..=170.0).contains(&secs) {
            wrong.push(format!("{n}: {secs:.0} s"));
        }
        let first = all.iter().find(|x| x.0 == "full").unwrap().2 * 240.0 / f64::from(s.bpm);
        if first > 32.0 {
            wrong.push(format!("{n}: first drop at {first:.0} s"));
        }
        let fall = (0..all.len() - 1)
            .find(|k| all[*k].0 == "full" && all[k + 1].0 == "rise")
            .unwrap();
        let after = all[fall + 1..].iter().filter(|x| x.0 == "full").count();
        if after > 2 {
            wrong.push(format!("{n}: {after} full scenes after the breakdown"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// ---- Dark: two bows that part, and meet once ----

/// Of the bars in which both bows play, from when to when, and whether what the
/// two of them play is the same: the same notes, in whatever octave, together.
fn bows(p: &Piece, bars: usize) -> Vec<(usize, bool)> {
    let of = |who: &str, bar: usize| -> std::collections::BTreeSet<(i64, i64)> {
        (p.beats.iter())
            .filter(|b| b.who == who && b.at >= bar as f64 - 1e-6 && b.at < bar as f64 + 1.0 - 1e-6)
            .filter_map(|b| match b.what {
                Sound::Note(m) => Some((
                    ((b.at - bar as f64) * 32.0).round() as i64,
                    (m.round() as i64).rem_euclid(12),
                )),
                _ => None,
            })
            .collect()
    };
    (0..bars)
        .map(|k| (k, of("bows", k), of("upper", k)))
        .filter(|(_, a, b)| !a.is_empty() && !b.is_empty())
        .map(|(k, a, b)| (k, a == b))
        .collect()
}

/// The second bow begins with the first, slips away from it, and is with it again
/// once: in the finale, from the bar where it is written, and until the close.
/// In no bar between is what they play the same.
#[test]
fn the_bows_of_dark_meet_once_and_late() {
    let mut wrong = Vec::new();
    for n in 93_900..93_940 {
        let p = super::super::styled("breakcore", "dark", n).unwrap_or_else(|e| panic!("{e}"));
        let s = song("page", &p.page, shelf).unwrap_or_else(|e| panic!("{n}: {e}"));
        let slip = p.versions.iter().find(|v| v.phrase == "shadow").unwrap();
        let home: Vec<f64> = (p.versions.iter())
            .filter(|v| v.phrase == "shadow" && v.said.contains("(back-to figure)"))
            .map(|v| v.from)
            .collect();
        if home.len() != 1 {
            wrong.push(format!("{n}: home {} times", home.len()));
            continue;
        }
        let end = s.music.len.0.to_f64().round() as usize;
        let all = bows(&p, end);
        let late = sections(&s)
            .iter()
            .rposition(|x| x.0 != "full" && x.0 != "close")
            .unwrap();
        let finale = sections(&s)[late].3;
        let (first, meet) = (slip.from as usize, home[0] as usize);
        let before = all.iter().filter(|b| b.0 < first).all(|b| b.1);
        let apart: Vec<usize> = (all.iter())
            .filter(|b| (first..meet).contains(&b.0) && b.1)
            .map(|b| b.0 + 1)
            .collect();
        let close = (sections(&s).iter())
            .find(|x| x.0 == "close")
            .unwrap()
            .2
            .round() as usize;
        let mut together = all.iter().filter(|b| (meet..close).contains(&b.0));
        let met = together.clone().count() == close - meet && together.all(|b| b.1);
        if !before || !apart.is_empty() || !met || home[0] < finale - 1e-6 {
            wrong.push(format!(
                "{n}: slips at {}, together already in {apart:?}, home at {} of {end}, finale {finale}, met {met}",
                first + 1,
                meet + 1
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Where a song of dark is cut dead everybody strikes once, on the first beat of
/// the bar before the last, the kit with kick, snare and crash and none of them
/// late; nothing comes after it, and the voice and the bell hang over it to the end.
#[test]
fn dark_stops_on_one_blow_and_lets_it_ring() {
    let (mut wrong, mut dead) = (Vec::new(), 0);
    for n in 93_900..93_940 {
        let p = super::super::styled("breakcore", "dark", n).unwrap_or_else(|e| panic!("{e}"));
        let s = song("page", &p.page, shelf).unwrap_or_else(|e| panic!("{n}: {e}"));
        let last = sections(&s).pop().unwrap();
        if last.1 < 0.9 {
            continue;
        }
        dead += 1;
        let (blow, end) = (last.3 - 2.0, last.3);
        let (mut kit, mut ringing) = (Vec::new(), Vec::new());
        for e in &s.music.events {
            let (at, stops) = (e.at.to_f64(), e.at.to_f64() + e.len.to_f64());
            let who = e.part.as_deref().unwrap_or("-");
            match &e.what {
                What::Read(_) if stops > blow + 1e-9 => wrong.push(format!("{n}: tape at {at}")),
                What::Hit { drum, .. } if at > blow - 0.03 => {
                    kit.push(format!("{drum:?}"));
                    if e.at.num() != blow as i64 || e.at.den() != 1 {
                        wrong.push(format!("{n}: {drum:?} at {at}, not {blow}"));
                    }
                }
                What::Note { .. } if at > blow - 0.03 => {
                    if (at - blow).abs() > 1e-9 {
                        wrong.push(format!("{n}: {who} at {at}, not {blow}"));
                    }
                    if stops > end - 0.1 {
                        ringing.push(who);
                    }
                }
                _ => {}
            }
        }
        kit.sort();
        ringing.sort_unstable();
        if kit != ["Crash", "Kick", "Snare"] || ringing != ["lead", "toll"] {
            wrong.push(format!("{n}: {kit:?} struck, {ringing:?} ring"));
        }
    }
    assert!(wrong.is_empty() && dead > 9, "{dead} cut dead: {wrong:#?}");
}

/// The voice of dark is waited for: it is not in the opening, and is away for one
/// whole still or full at least. (So its scenes are written. What joins two of them
/// may bring her in, and no sooner than two beats before her own scene.)
fn dark_waits_for_its_voice(page: &str) -> Result<(), String> {
    let of = |page: &str| song("page", page, shelf).map_err(|e| e.to_string());
    let sung = |s: &Song, from: f64, to: f64| {
        (s.music.events.iter()).any(|e| {
            let at = e.at.to_f64();
            e.part.as_deref() == Some("lead")
                && matches!(e.what, What::Note { .. })
                && at + e.len.to_f64() > from + 1e-6
                && at < to - 1e-6
        })
    };
    let (seamed, plain) = (of(page)?, of(&super::seams::without(page, None).0)?);
    let all = sections(&plain);
    let opens = sung(&plain, all[0].2, all[0].3);
    let away = |x: &&(String, f32, f64, f64)| !sung(&plain, x.2, x.3);
    let waited = all
        .iter()
        .filter(away)
        .any(|x| x.0 == "still" || x.0 == "full");
    if opens || !waited {
        return Err(format!("sung at once {opens}, away {waited}"));
    }
    match all
        .iter()
        .filter(away)
        .find(|x| sung(&seamed, x.2, x.3 - 0.52))
    {
        Some(x) => Err(format!("she comes too soon in the {} at {}", x.0, x.2)),
        None => Ok(()),
    }
}

#[test]
fn the_voice_of_dark_is_waited_for() {
    let (mut wrong, mut planted) = (Vec::new(), 0);
    for n in 93_900..93_940 {
        let page = super::super::page_as("breakcore", "dark", n).unwrap();
        if let Err(why) = dark_waits_for_its_voice(&page) {
            wrong.push(format!("{n}: {why}"));
        }
        // (Planted: she is there a whole bar before.)
        if page.contains("(upbeat 2 lead)") {
            let soon = page.replacen("(upbeat 2 lead)", "(swells 4 lead)", 1);
            let said = dark_waits_for_its_voice(&soon);
            assert!(said.is_err_and(|e| e.contains("too soon")), "{n}");
            planted += 1;
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(planted > 5, "{planted}");
}

/// Of a song that leaves one player alone in its last scene, two bars there in
/// which that one says the same; and how many bars were asked, none if there are
/// two players or more.
fn said_twice_alone(p: &Piece, s: &Song) -> (usize, Option<String>) {
    let last = sections(s).pop().unwrap();
    let bar = s.meter.to_f64();
    let of = |b: &&Beat| b.at > last.2 - 1e-6 && b.at < last.3 - 1e-6;
    let who: std::collections::BTreeSet<&str> =
        p.beats.iter().filter(of).map(|b| b.who.as_str()).collect();
    if who.len() != 1 {
        return (0, None);
    }
    let mut bars: std::collections::BTreeMap<i64, Vec<String>> = Default::default();
    for b in p.beats.iter().filter(of) {
        let into = (b.at - last.2) / bar + 1e-6;
        let at = (into.fract() * 64.0).round();
        let said = format!("{at} {:?}", b.what);
        bars.entry(into.floor() as i64).or_default().push(said);
    }
    let all: Vec<_> = bars.iter().collect();
    let twice = all.iter().enumerate().find_map(|(i, a)| {
        let b = all[..i].iter().find(|b| b.1 == a.1)?;
        Some(format!(
            "bars {} and {} of the exit: {:?}",
            b.0 + 1,
            a.0 + 1,
            a.1
        ))
    });
    (all.len(), twice)
}

/// Whoever is left alone at the end of a dark song, or a witch's, says nothing twice. (93079
/// did, as it was: its tune's third bar ended as her way home began.)
#[test]
fn nobody_left_alone_says_a_bar_twice() {
    let page = include_str!("homes/dark-93079.vau");
    let p = super::super::piece_of("breakcore", 0, page.into()).unwrap_or_else(|e| panic!("{e}"));
    let s = song("page", page, shelf).unwrap_or_else(|e| panic!("{e}"));
    let (_, wrong) = said_twice_alone(&p, &s);
    assert!(wrong.unwrap().contains("bars 2 and 3"));
    for world in ["dark", "witch"] {
        let (mut wrong, mut alone) = (Vec::new(), 0);
        for n in 93_040..93_240 {
            let (p, s) = played_in(world, n);
            let (bars, twice) = said_twice_alone(&p, &s);
            alone += usize::from(bars > 0);
            wrong.extend(twice.map(|w| format!("{n}: {w}")));
        }
        assert!(
            wrong.is_empty() && alone >= 20,
            "{world}, {alone} alone: {wrong:#?}"
        );
    }
}

/// The call of witch comes back three times at least, each time off a copy of the
/// last copy; and the drums that burst out between strike twice as often a bar as
/// those under it, some forty times in the maddest bar of four. No bell is over F#6.
#[test]
fn witch_comes_back_worse_and_bursts_out_between() {
    let mut wrong = Vec::new();
    for n in 94_000..94_040 {
        let (p, s) = played_in("witch", n);
        let copies: Vec<usize> = (p.versions.iter())
            .filter(|v| v.phrase == "worn-call")
            .map(|v| v.text.matches("(dub ").count())
            .collect();
        let a_bar = |role: &str| {
            let of: Vec<_> = sections(&s).into_iter().filter(|x| x.0 == role).collect();
            let struck = (p.beats.iter())
                .filter(|b| b.who == "drums" && matches!(b.what, Sound::Kick | Sound::Snare))
                .filter(|b| of.iter().any(|x| (x.2 - 1e-6..x.3 - 1e-6).contains(&b.at)));
            struck.count() as f64 / of.iter().map(|x| x.3 - x.2).sum::<f64>()
        };
        let (burst, under) = (a_bar("full"), a_bar("quiet"));
        let mut strokes = std::collections::BTreeMap::<i64, usize>::new();
        let mut top = 0.0f32;
        for b in &p.beats {
            match b.what {
                Sound::Note(pitch) if b.who == "bells" => top = top.max(pitch),
                Sound::Note(_) => {}
                _ if b.who == "drums" => {
                    *strokes
                        .entry((b.at / s.meter.to_f64() + 1e-6) as i64)
                        .or_default() += 1;
                }
                _ => {}
            }
        }
        let most = strokes.values().max().copied().unwrap_or(0);
        if (most as f64) < 38.0 * s.meter.to_f64() || top > 90.0 {
            wrong.push(format!("{n}: {most} strokes in a bar, bells up to {top}"));
        }
        if copies.len() < 3 || copies.windows(2).any(|w| w[1] <= w[0]) || burst < 2.0 * under {
            wrong.push(format!(
                "{n}: copies {copies:?}, strokes {burst:.1} against {under:.1}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// How far under its first full scene (eight bars of it) a song's first four bars
/// lie, in LU, of the whole mix.
fn held_back(p: &Piece, bar: f64) -> f32 {
    use crate::pattern::{lower::RATE, measure};
    let (chart, rate) = (&p.score.chart, RATE as f32);
    let full = chart.sections.iter().find(|s| s.name.starts_with("full"));
    let from = full.unwrap().span.from().to_f64();
    let (bpm, to) = (chart.bpm.get(), from + 8.0 * bar);
    let heard = measure::first(&p.score, measure::frame(to, bpm, rate)).unwrap();
    let loud = |bars| measure::loudness(&heard, rate, bpm, bars);
    loud((from, to)) - loud((0.0, 4.0 * bar))
}

/// No song of these worlds gives its blast away at the start: those that came
/// nearest are asked. (Metal 70 did, as it was: all of the wall from its first bar.
/// A voice alone is not to be measured so: witch's singer gives nothing away, is
/// brought up by the desk however soft she is written, and was lost when she was.)
#[test]
fn what_is_to_come_is_held_back() {
    let page = include_str!("homes/metal-70.vau");
    let p = super::super::piece_of("breakcore", 0, page.into()).unwrap_or_else(|e| panic!("{e}"));
    let was = held_back(&p, 1.0);
    let near: Vec<String> = std::thread::scope(|all| {
        let asked = [
            ("metal", [93_079, 93_800, 93_801]),
            ("war", [93_055, 93_058, 93_075]),
            ("gaze", [93_043, 93_057, 93_060]),
        ]
        .map(|(world, songs)| {
            all.spawn(move || {
                let by = songs.map(|n| {
                    let (p, s) = played_in(world, n);
                    (n, held_back(&p, s.meter.to_f64()))
                });
                let near = by.iter().filter(|b| b.1 < 6.0);
                near.map(|(n, by)| format!("{world} {n}: {by:.1}"))
                    .collect::<Vec<_>>()
            })
        });
        asked.into_iter().flat_map(|a| a.join().unwrap()).collect()
    });
    assert!(
        was < 6.0 && near.is_empty(),
        "70 as it was {was:.1}; {near:?}"
    );
}

/// A look, not a law.
#[test]
fn look_at_dark() {
    let mut said = Vec::new();
    for n in 93_900..93_940 {
        let page = super::super::page_as("breakcore", "dark", n).unwrap();
        said.push(format!(
            "DARK|{n}|real {:?}",
            dark_waits_for_its_voice(&page)
        ));
        let at: Vec<usize> = page.match_indices("(upbeat 2 lead)").map(|m| m.0).collect();
        for (k, at) in at.iter().enumerate() {
            let (before, after) = page.split_at(*at);
            let soon = format!(
                "{before}{}",
                after.replacen("(upbeat 2 lead)", "(swells 4 lead)", 1)
            );
            let seam = before
                .rfind("(seam ")
                .map(|i| page[i..].chars().take(90).collect::<String>());
            said.push(format!(
                "DARK|{n}|plant {k} {:?}|{seam:?}",
                dark_waits_for_its_voice(&soon)
            ));
        }
        if n == 93_905 {
            let plain = song("page", &super::seams::without(&page, None).0, shelf).unwrap();
            let seamed = song("page", &page, shelf).unwrap();
            let soon = song(
                "page",
                &page.replacen("(upbeat 2 lead)", "(swells 4 lead)", 1),
                shelf,
            )
            .unwrap();
            for (what, s) in [("plain", &plain), ("seamed", &seamed), ("soon", &soon)] {
                for x in sections(s) {
                    let lead: Vec<String> = (s.music.events.iter())
                        .filter(|e| {
                            e.part.as_deref() == Some("lead") && matches!(e.what, What::Note { .. })
                        })
                        .map(|e| (e.at.to_f64(), e.at.to_f64() + e.len.to_f64()))
                        .filter(|t| t.1 > x.2 && t.0 < x.3)
                        .map(|t| format!("{:.2}-{:.2}", t.0, t.1))
                        .collect();
                    let ends = lead.iter().rev().take(2).cloned().collect::<Vec<_>>();
                    said.push(format!(
                        "DARK|{n}|{what}|{x:?}|{} notes, first {:?}, last {ends:?}",
                        lead.len(),
                        lead.first()
                    ));
                }
            }
        }
    }
    panic!("looked:\n{}", said.join("\n"));
}
