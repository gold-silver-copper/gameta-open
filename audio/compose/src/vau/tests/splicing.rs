//! Tape cut in its text: what each edit of `songs/splicing.vau` writes, and
//! that what is written is what is heard.

use super::super::books::shelf;
use super::super::music::{Event, What};
use super::super::play::Song;
use super::super::read::read;
use super::super::tape::heads;
use super::super::{Beat, Piece, Sound, song};

/// Songs of the world about one break.
const SONGS: std::ops::Range<u64> = 84_000..84_016;

const PAGE: &str = "(use \"editor\") (use \"rewriting\") (use \"splicing\")
(phrase amen (reel 150 0.3 (grid (kick \"X---------------\") (snare \"----X-------X---\"))))
(phrase rush (reel 150 0.3 (grid (kick \"XXXXXXXXXXXXXXXX\"))))
(phrase first-break (spliced amen (bar 1 2 3 4) (bar 1 2 3 4)))
(phrase break first-break)
(phrase theme (tune (1 1) (2 1) (3 1) (4 1) (5 4)))
(phrase singing (spliced theme (bar 1 2 3 4) (bar 1 2 3 4)))
(phrase rule (then (cut-at 1 4 (roll 2 1 0)) (swapped 2 2 3)))";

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
            "(cut-at 1 4 (roll 2 1 0))",
            "(bar 1 2 3 (roll 2 1 0 4)) (bar 1 2 3 4)",
        ),
        (
            "(cut-at 2 3 backwards)",
            "(bar 1 2 3 4) (bar 1 2 (backwards 3) 4)",
        ),
        // (Cut again, it is the tape's own beat that is cut.)
        (
            "(cut-at 2 3 backwards) (cut-at 2 3 (again 1/8))",
            "(bar 1 2 3 4) (bar 1 2 (again 1/8 3) 4)",
        ),
        (
            "(cut-at 1 2 backwards) (swapped 1 2 4)",
            "(bar 1 4 3 (backwards 2)) (bar 1 2 3 4)",
        ),
        (
            "(let-in rush 2)",
            "(bar 1 2 3 4) (bar 1 2 (from rush 3) (from rush 4))",
        ),
        // (One beat of a bar is taken out, and no more.)
        (
            "(cut-at 1 2 taken-out) (cut-at 1 3 taken-out)",
            "(bar 1 (taken-out 2) 3 4) (bar 1 (taken-out 2) 3 4)",
        ),
        // (What is so already is done to the next.)
        (
            "(cut-at 1 3 backwards) (cut-at 1 3 backwards)",
            "(bar 1 2 (backwards 3) (backwards 4)) (bar 1 2 3 4)",
        ),
        (
            "(let-in rush 2) (let-in rush 2)",
            "(bar 1 2 (from rush 3) (from rush 4)) (bar 1 2 (from rush 3) (from rush 4))",
        ),
        (
            "(cut-half 2 backwards)",
            "(bar 1 2 3 4) (bar 1 2 (backwards 3) (backwards 4))",
        ),
        ("rule", "(bar 1 2 3 (roll 2 1 0 4)) (bar 1 3 2 4)"),
    ] {
        assert_eq!(
            became("1", "break", edit),
            format!("(spliced amen {wrote})"),
            "{edit}"
        );
    }
    let worn = became("1", "break", "(worn-by 0.15)");
    assert!(worn.starts_with("(spliced (reel 150 0.45 "), "{worn}");
    let copy = became("1", "break", "(cut-at 1 2 backwards) (dubbed 0.6)");
    assert_eq!(
        copy,
        "(spliced (dub 0.6 (spliced amen (bar 1 (backwards 2) 3 4) (bar 1 2 3 4))) \
         (bar 1 2 3 4) (bar 1 2 3 4))"
    );
    // (There is no fourth beat in three: the third is cut.)
    let three = became("3/4", "break", "(cut-at 1 4 backwards) (swapped 2 3 4)");
    assert_eq!(
        three,
        "(spliced amen (bar 1 2 (backwards 3) 4) (bar 1 3 2 4))"
    );
}

#[test]
fn a_rule_moves_on_and_leaves_the_first_beat_alone() {
    let on = became("1", "rule", "(moved-on 7 1)");
    assert_eq!(on, "(then (cut-at 8 2 (roll 2 1 0)) (swapped 1 2 3))");
    let by = became("1", "rule", "(cut-by backwards)");
    assert_eq!(by, "(then (cut-at 1 4 backwards) (swapped 2 2 3))");
}

#[test]
fn what_is_written_is_what_is_heard() {
    let s = played(
        "1",
        "(section 2 full (drums (loop break)))
         (section 2 full (rewrite break (swapped 1 2 4)) (drums (loop break)))
         (section 2 full (drums (loop break)))
         (section 2 full (drums (loop first-break)))",
    );
    let c = cues(&s);
    let whole = [0, 4, 8, 12, 0, 4, 8, 12].map(Some);
    assert_eq!(c[..8], whole);
    let cut = [0, 12, 8, 4, 0, 4, 8, 12].map(Some);
    assert_eq!(c[8..16], cut);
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
         (section 2 full (rewrite singing (swapped 1 2 3)) (lead (loop singing)))",
    );
    assert_eq!(notes(&s, 0.0), notes(&s, 2.0));
    let pitches: Vec<f32> = notes(&s, 4.0).iter().map(|n| n.2).collect();
    assert_eq!(pitches, [60.0, 64.0, 62.0, 65.0, 67.0]);
}

#[test]
fn two_tapes_take_turns_by_two_bars() {
    let s = played(
        "1",
        "(section 8 full (rewrite break (swapped 1 2 3) (swapped 2 2 3))
           (drums (by-turns first-break break)))",
    );
    let c = cues(&s);
    for (bar, own) in c.chunks(4).enumerate() {
        let want = if bar / 2 % 2 == 0 {
            [0, 4, 8, 12]
        } else {
            [0, 8, 4, 12]
        };
        assert_eq!(own, want.map(Some), "bar {}", bar + 1);
    }
}

// ---- The world about one break ----

/// A song of it: what the radio would play, and its music.
fn splicecore(n: u64) -> (Piece, Song) {
    let p = super::super::styled("breakcore", "splicecore", n).unwrap_or_else(|e| panic!("{e}"));
    let s = song("page", &p.page, shelf).unwrap_or_else(|e| panic!("{n}: {e}"));
    (p, s)
}

/// Its sections: role, heat, from and to (bars of four beats).
fn sections(s: &Song) -> Vec<(String, f32, f64, f64)> {
    (s.music.events.iter())
        .filter_map(|e| match &e.what {
            What::Section { role, heat } => {
                let at = e.at.to_f64();
                Some((role.to_string(), *heat, at, at + e.len.to_f64()))
            }
            _ => None,
        })
        .collect()
}

/// How many beats of what a break has become are not simply the tape's own,
/// in their own places, on the outermost tape there is.
fn cut(break_: &str) -> usize {
    let trees = read("t", break_).unwrap();
    let bars = trees[0].list().unwrap().iter().skip(2);
    bars.flat_map(|b| b.list().unwrap().iter().enumerate().skip(1))
        .filter(|(k, beat)| beat.to_string() != k.to_string())
        .count()
}

#[test]
fn a_drop_starts_from_what_the_last_one_left() {
    for n in SONGS {
        let (p, s) = splicecore(n);
        let became: Vec<(f64, &str, usize)> = (p.steps.iter())
            .filter(|s| s.said.starts_with("(rewrite break "))
            .map(|s| (s.from, s.said.as_str(), cut(&s.wrote)))
            .collect();
        assert!(became.len() >= 9, "{n}: {}", became.len());
        for w in became.windows(2) {
            // (A copy is not cut yet; else no cut is ever undone, but where
            // two that changed places change back, or a beat is let in.)
            let copied = w[1].1.contains("(dubbed ") || w[1].1.contains("(slowed ");
            assert_eq!(copied, w[1].2 == 0, "{n}: {w:?}");
            assert!(copied || w[1].2 + 2 >= w[0].2, "{n}: {w:?}");
        }
        // Two bars of four are the tape's own, on whatever tape that is.
        for s in p
            .steps
            .iter()
            .filter(|s| s.said.starts_with("(rewrite break "))
        {
            let trees = read("t", &s.wrote).unwrap();
            for (k, bar) in trees[0].list().unwrap().iter().skip(2).enumerate() {
                let whole = bar.to_string() == "(bar 1 2 3 4)";
                assert!(whole || k % 2 == 1, "{n} bar {}: {bar}", k + 1);
            }
        }
        // Every edit changes something, and few fall on one bar.
        let mut at: std::collections::BTreeMap<i64, usize> = Default::default();
        let mut now: std::collections::BTreeMap<&str, &str> = Default::default();
        for s in p.steps.iter().filter(|s| s.said.starts_with("(rewrite ")) {
            let what = s.said.split(' ').nth(1).unwrap();
            assert_ne!(
                now.insert(what, &s.wrote),
                Some(&*s.wrote),
                "{n}: {}",
                s.said
            );
            *at.entry((s.from * 16.0).round() as i64).or_default() += 1;
        }
        assert!(at.values().all(|k| *k <= 2), "{n}: {at:?}");
        let at = became.iter().rposition(|b| b.2 == 0).unwrap();
        let (before, after) = (became[at - 1].2, became.last().unwrap().2);
        assert!(before >= 6 && after >= 6, "{n}: {before} {after}");
        // The tune is cut by the same rule, and says itself whole at last.
        let tune = p
            .steps
            .iter()
            .filter(|s| s.said == "(rewrite singing rule)");
        assert!(tune.count() >= 2, "{n}");
        let last = p.page.rfind("(lead (dark 0.45 (loop theme)))");
        assert!(last > p.page.rfind("(loop singing)"), "{n}");
        // Something is rewritten to the end, and only what is being played.
        let sections = sections(&s);
        for role in ["full", "close"] {
            let x = sections.iter().rfind(|x| x.0 == role).unwrap();
            let own = |v: &&crate::vau::Version| (x.2..x.3).contains(&v.from);
            assert!(p.versions.iter().any(|v| own(&v)), "{n}: {role}");
        }
        for x in sections.iter().filter(|x| x.0 == "still") {
            assert!(
                p.versions.iter().all(|v| !(x.2..x.3).contains(&v.from)),
                "{n}"
            );
        }
        // Nothing is said a second way in advance.
        assert!(!p.page.contains("(phrase other-break"), "{n}");
    }
}

/// In the finale's second half the drums play the first break as the first
/// ride played it, and a tape-deck what it has become.
#[test]
fn the_first_break_comes_back_whole_over_what_it_has_become() {
    for n in SONGS {
        let (_, s) = splicecore(n);
        let all = sections(&s);
        let ride = all.iter().find(|x| x.0 == "quiet").unwrap();
        let last = all.iter().rfind(|x| x.0 == "full").unwrap();
        let strokes = |who: &str, from: f64, bars: f64| -> Vec<(i64, i64)> {
            let own = (s.music.events.iter()).filter(|e| e.part.as_deref() == Some(who));
            let bars = bars * s.meter.to_f64();
            own.filter(|e| (from - 1e-9..from + bars - 1e-9).contains(&e.at.to_f64()))
                .filter_map(|e| match &e.what {
                    What::Read(r) => Some((((e.at.to_f64() - from) * 64.0).round() as i64, r.cue)),
                    _ => None,
                })
                .collect()
        };
        // (Three bars: the song's own flight of stairs is in the ride's fourth.)
        assert_eq!(strokes("drums", ride.2, 3.0), strokes("drums", last.2, 3.0));
        let became = strokes("deck", last.2, 8.0);
        assert!(!became.is_empty(), "{n}");
        assert_ne!(became, strokes("drums", last.2, 8.0), "{n}");
    }
}

/// What the ten worlds are held to.
#[test]
fn a_song_about_one_break_keeps_what_the_others_keep() {
    for n in SONGS {
        let (p, s) = splicecore(n);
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
/// tuned to the key's own root (as `machine.rs` holds every world to).
#[test]
fn no_cut_of_the_break_buzzes() {
    for n in SONGS {
        let (_, s) = splicecore(n);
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
                assert!(run < 3, "{n} {who} bar {:.2}: {ms:.0} ms", at.to_f64());
            }
        }
    }
}

/// No edit is without effect: each makes another text of its phrase.
#[test]
fn no_edit_writes_what_was_there() {
    let (mut idle, mut edits) = (Vec::new(), 0);
    for n in 84_000..84_040 {
        let p = super::super::styled("breakcore", "splicecore", n).unwrap();
        let mut now: std::collections::BTreeMap<&str, String> = Default::default();
        for v in &p.versions {
            edits += 1;
            let text = read("version", &v.text).unwrap().remove(0).to_string();
            if now.insert(&v.phrase, text.clone()) == Some(text) {
                idle.push(format!("{n} bar {}: {}", v.from, v.said));
            }
        }
    }
    assert!(idle.is_empty(), "{} of {edits}: {idle:#?}", idle.len());
}

/// Who begins what, and when, before anyone's hands are in it.
fn heard(page: &str) -> Vec<(f64, String)> {
    let s = super::super::as_written("page", page, shelf).unwrap_or_else(|e| panic!("{e}"));
    (s.music.events.iter())
        .filter_map(|e| {
            let what = match &e.what {
                What::Note { pitch, .. } => pitch.to_string(),
                What::Read(r) => format!("{} of {}", r.said(), r.reel.name),
                _ => return None,
            };
            Some((e.at.to_f64(), format!("{:?} {:?} {what}", e.at, e.part)))
        })
        .collect()
}

/// And each edit of anything that is played (a rule and a blade are not) is
/// heard before the next one of it: with that line doing nothing, something
/// else sounds.
#[test]
fn every_edit_is_heard() {
    let mut idle = Vec::new();
    // (One in four, one in three and one in seven eighths.)
    for n in [84_103, 84_105, 84_102] {
        let (p, _) = splicecore(n);
        let all = heard(&p.page);
        for (k, v) in p.versions.iter().enumerate() {
            if matches!(&*v.phrase, "rule" | "blade") {
                continue;
            }
            let next = p.versions[k + 1..].iter().find(|o| o.phrase == v.phrase);
            let until = next.map_or(f64::MAX, |o| o.from);
            let lines = p.page.split_inclusive('\n').take(v.by.0 as usize - 1);
            let place = lines.map(str::len).sum::<usize>() + v.by.1 as usize - 1;
            let mut deep = 0;
            let len = p.page[place..]
                .find(|c| {
                    deep += i32::from(c == '(') - i32::from(c == ')');
                    deep == 0
                })
                .unwrap();
            let without = format!(
                "{}(rewrite {} (then)){}",
                &p.page[..place],
                v.phrase,
                &p.page[place + len + 1..]
            );
            let within = |all: &[(f64, String)]| -> std::collections::BTreeSet<String> {
                (all.iter())
                    .filter(|e| (v.from..until).contains(&e.0))
                    .map(|e| e.1.clone())
                    .collect()
            };
            if within(&all) == within(&heard(&without)) {
                idle.push(format!("{n} bar {}: {}", v.from, v.said));
            }
        }
    }
    assert!(idle.is_empty(), "{idle:#?}");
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
        let page = super::super::page_as("breakcore", "splicecore", n).unwrap();
        let free = (page.replace("(loop singing)", "(loop (free singing))"))
            .replace("(loop theme)", "(loop (free theme))");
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
