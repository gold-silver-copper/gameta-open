//! The seams between two scenes: what a page writes there, and what the desk
//! does there of its own.

use super::ringing::{at, faders};
use super::*;
use crate::pattern::score::Part;
use crate::vau::eval::{Eval, Here, Names, World};
use crate::vau::music::Event;
use crate::vau::play;
use std::rc::Rc;

/// A quiet scene, a loud one that rewrites its tune on the way, and the quiet
/// one again, with these lines between them.
fn page(first: &str, second: &str) -> String {
    format!(
        "(use \"rewriting\") (use \"forms\") (use \"seams\")
(phrase way (chords (1 1) (6 1) (4 1) (5 1)))
(phrase theme (seq (tune (5 1) (3 1) (4 1/2) (3 1/2) (1 1)) (tune (6 2) (4 2)) (tune (5 1) (4 1) (3 2)) (tune (2 1) (1 3))))
(phrase beat (grid (kick \"X-------X-------\") (snare \"----X-------X---\") (hats \"x-x-x-x-x-x-x-x-\")))
(phrase low-line (pulse \"X-----X---------\" (roots (low (low way)))))
(phrase calm (section 4 quiet 0.4 (over way) (held (loop (low way)))))
(phrase drop (section 8 full 0.9 (over way) (drums (loop beat)) (bass (loop low-line)) (lead (loop (free theme))) (at 5 (rewrite theme (moved 1)))))
(song t (bpm 120) (key d minor) (players (drums kit) (bass bassgtr) (lead viola) (held pad))
  calm
{first}
 drop
{second}
 calm)"
    )
}

fn sung(page: &str) -> play::Song {
    // (As written: hands hear who else is there, and hold all they hold after it
    // otherwise.)
    super::super::as_written("t", page, shelf).unwrap_or_else(|e| panic!("{e}\n{page}"))
}

/// What sounds, or stops what sounds, a sixteenth at a time, and what is struck:
/// a note or a tape that is cut in two and goes on is what it was.
fn heard(s: &play::Song) -> std::collections::BTreeSet<(i64, String, String)> {
    let mut all = std::collections::BTreeSet::new();
    let step = |t: Q| (t.to_f64() * 768.0).round() as i64;
    for e in &s.music.events {
        let who = e.part.as_deref().unwrap_or("-").to_owned();
        let end = e.at.plus(e.len).unwrap();
        let what = match &e.what {
            What::Section { .. } | What::Stands(_) | What::Joins(_) => continue,
            What::Note { pitch, .. } => {
                all.insert((step(e.at), who.clone(), "struck".to_owned()));
                format!("{pitch}")
            }
            What::Read(_) => String::new(),
            // (A rise that is over sooner began where it did: its end tells it.)
            What::Sweep { up, .. } => {
                all.insert((step(e.at), who.clone(), format!("sweeps {up}")));
                all.insert((step(end), who, format!("has swept {up}")));
                continue;
            }
            other => {
                all.insert((step(e.at), who, format!("{other:?} {:?}", e.len)));
                continue;
            }
        };
        for k in e.at.times(16).unwrap().floor().. {
            let from = Q::sixteenths(k);
            if from >= end {
                break;
            }
            let Some(own) = e.within(from, Q::sixteenths(k + 1)).unwrap() else {
                continue;
            };
            let what = match &own.what {
                What::Read(r) => r.said(),
                _ => what.clone(),
            };
            all.insert((step(own.at), who.clone(), what));
        }
    }
    all
}

/// From when to when two songs differ.
fn apart(a: &play::Song, b: &play::Song) -> Option<(f64, f64)> {
    let (a, b) = (heard(a), heard(b));
    let bar = |s: i64| s as f64 / 768.0;
    let first = a.symmetric_difference(&b).next()?;
    let last = a.symmetric_difference(&b).last()?;
    Some((bar(first.0), bar(last.0)))
}

/// All there is of a song: each event with its force, its place on the page, its
/// light and its tape, as often as it is there; its versions; and its score.
fn whole(s: &play::Song) -> (Vec<Event>, Vec<Version>, String) {
    let score = play::score(s).unwrap().0;
    let parts = format!("{:?} {:?}", score.parts(), score.chart.desk);
    (s.music.events.clone(), s.versions.clone(), parts)
}

/// Who is taken out of a scene plays there what they play in it, whoever of the
/// others they hear or take turns with; and nobody else is played for it.
#[test]
fn who_is_taken_out_of_a_scene_is_played_alone() {
    let of = |seam: &str, lead: &str| {
        page(seam, "")
            .replace("(drums kit)", "(drums kit) (tape tight-kit)")
            .replace(
                "(drums (loop beat))",
                "(drums (loop beat)) (tape (loop beat))",
            )
            .replace(
                "(bass (loop low-line))",
                "(bass (loop (pulse (struck kick (their drums)) (roots (low (low way))))))",
            )
            .replace("(lead (loop (free theme)))", &format!("(lead {lead})"))
    };
    let tune = "(loop (free theme))";
    let struck = |s: &play::Song, who: &str, from: f64| -> Vec<(i64, String)> {
        let mut all: Vec<_> = (s.music.events.iter())
            .filter(|e| e.part.as_deref() == Some(who))
            .filter_map(|e| {
                let at = ((e.at.to_f64() - from) * 64.0).round() as i64;
                let what = match e.what {
                    What::Hit { drum, .. } => format!("{drum:?}"),
                    What::Note { .. } => "note".to_owned(),
                    _ => return None,
                };
                (0..64).contains(&at).then_some((at, what))
            })
            .collect();
        all.sort();
        all
    };
    // (The loud scene is bars 4 to 12.)
    for who in ["drums", "bass"] {
        let s = sung(&of(&format!("(seam calm drop (already 4 {who}))"), tune));
        let (early, own) = (struck(&s, who, 3.0), struck(&s, who, 11.0));
        assert!(!own.is_empty() && early == own, "{who}: {early:?}, {own:?}");
    }
    // (The two do take turns there: or it would tell nothing.)
    let s = sung(&of("", tune));
    let (one, other) = (struck(&s, "drums", 11.0), struck(&s, "tape", 11.0));
    assert!(!one.is_empty() && !other.is_empty() && one != other);
    // What a seam costs is not more where somebody it does not ask has more to do.
    let steps = |text: &str| {
        let mut ev = Eval::new(Box::new(shelf));
        ev.page = "t".into();
        let words = Here {
            names: Rc::new(Names::default()),
            world: Rc::new(World::default()),
        };
        ev.learn(crate::vau::WORDS, &words).unwrap();
        let here = Here {
            names: Names::under(&words.names),
            ..words
        };
        ev.text("t", text, &here).unwrap();
        ev.steps()
    };
    let costs = |ways: &str, lead: &str| {
        let seam = format!("(seam calm drop {ways})");
        steps(&of(&seam, lead)) - steps(&of("", lead))
    };
    let much = "(loop (seq (for k 40 (take 1/40 (free theme)))))";
    for ways in ["(already 4 drums)", "(already 4 bass)"] {
        assert_eq!(costs(ways, tune), costs(ways, much), "{ways}");
    }
    assert!(costs("(already 4 lead)", much) > costs("(already 4 lead)", tune) + 40);
}

/// Chords that a seam gives to somebody who does not reach them come down whole, an
/// octave or two; who reaches them has them where they are written.
#[test]
fn a_seam_gives_nobody_chords_out_of_reach() {
    let of = |who: &str, way: &str| -> (Vec<f32>, bool) {
        // (The chord that leans is an octave under the line it stands in.)
        let line = if way.starts_with("(leans") {
            "(keys (loop (high (high way))))"
        } else {
            "(keys (loop (high way)))"
        };
        let text = page(&format!("(seam calm drop {way})"), "")
            .replace("(held pad))", &format!("(held pad) (keys {who}))"))
            .replace(
                "(drums (loop beat))",
                &format!("(drums (loop beat)) {line}"),
            );
        let text = format!(
            "(op as-it-is ('old 'new beats '...who) here '(growing-in ,beats (keys (free (take 1 (loop (high (high theme))))))))\n{text}"
        );
        let s = sung(&text);
        let mut early: Vec<f32> = (s.music.events.iter())
            .filter(|e| e.part.as_deref() == Some("keys") && e.at < Q::bars(4))
            .filter_map(|e| match e.what {
                What::Note { pitch, .. } => Some(pitch),
                _ => None,
            })
            .collect();
        early.sort_by(f32::total_cmp);
        let p = piece_of("trap", 0, text).unwrap();
        (early, super::growing::every_part_is_in_reach(&p).is_none())
    };
    for way in ["(swells 4 keys)", "(leans 2 2 keys)"] {
        let (written, reached) = of("grand", way);
        assert!(reached && written.len() == 3, "{way}: {written:?}");
        let (low, reached) = of("trombone", way);
        assert!(reached, "{way}: {low:?}");
        let down: Vec<f32> = written.iter().zip(&low).map(|(a, b)| a - b).collect();
        assert!(down[0] >= 12.0 && down[0] % 12.0 == 0.0, "{way}: {down:?}");
        assert!(
            down.iter().all(|d| *d == down[0]) && low.len() == 3,
            "{way}: {down:?}"
        );
    }
    // (A trombone had the chord that leans two tones over its top.)
    let song = page_as("breakcore", "gaze", 93_075).unwrap();
    let song = piece_of("breakcore", 93_075, song).unwrap();
    assert_eq!(super::growing::every_part_is_in_reach(&song), None);
    // (Planted: a tune that is free, one note at a time, stands where it is.)
    let (asked, reached) = of("grand", "(as-it-is 4 keys)");
    assert!(reached && !asked.is_empty(), "{asked:?}");
    let (still, reached) = of("trombone", "(as-it-is 4 keys)");
    assert_eq!(still, asked);
    assert!(!reached, "nobody says that {still:?} is out of reach");
}

#[test]
fn a_seam_that_adds_nothing_leaves_the_song_as_it_was() {
    let plain = sung(&page("", ""));
    // (It has looked at both scenes, one that rewrites its tune among them.)
    let looked =
        "(seam calm drop (hinge 2 lead) (already 2 held) (swells 2 held) (stays-on 2 lead))";
    let after =
        "(seam drop calm (upbeat 2 lead) (closing-in 4 lead) (hinge 2 held) (stays-on 4 held))";
    let s = sung(&page(looked, after));
    assert_eq!(whole(&plain), whole(&s));
    // Planted: one that has something to say.
    let other = sung(&page("(seam calm drop (already 2 drums))", ""));
    assert!(apart(&plain, &other).is_some());
}

/// A scene with all in it that a look at it could leave changed: a choice that
/// is made again later, a loop that becomes another, a tape and its cuts, and
/// rewritings.
fn restless(seam: &str) -> String {
    format!(
        "(use \"rewriting\") (use \"forms\") (use \"seams\")
(phrase way (chords (1 1) (6 1) (4 1) (5 1)))
(phrase theme (seq (tune (5 1) (3 1) (4 1) (1 1)) (tune (6 2) (4 2))))
(phrase beat (grid (kick \"X-----X-X-------\") (snare \"----X-------X---\") (hats \"x-x-x-x-x-x-x-x-\")))
(phrase thrown (/ (between 0 99) 100))
(phrase calm (section 4 quiet 0.4 (over way) (held (loop (low way)))))
(phrase drop (section 8 full 0.9 (over way) (rewrite theme (moved 1)) (drums (loop (unravel 1 beat)))
  (lead (loud (* 3 thrown) (loop (free theme)))) (at 5 (rewrite theme mirrored))))
(song t (bpm 120) (key d minor) (players (drums kit) (lead viola) (held pad))
  calm
{seam}
 drop (rewrite theme turned-round) drop calm)"
    )
}

#[test]
fn a_scene_that_is_only_looked_at_is_left_as_it_was() {
    let plain = sung(&restless(""));
    let looked = sung(&restless(
        "(seam calm drop (hinge 2 lead) (already 2 held) (closing-in 4 held))",
    ));
    assert_eq!(whole(&plain), whole(&looked));
    // Looked at, and somebody heard: nothing else has changed by it.
    let heard = sung(&restless("(seam calm drop (already 2 drums))"));
    let (a, b) = apart(&plain, &heard).unwrap();
    assert!(a >= 3.48 && b <= 4.02, "{a} to {b}");
    assert_eq!(plain.versions, heard.versions);
    // Planted: the same scene played for nothing, and nothing put back.
    let played = sung(&restless("(take 0 drop)"));
    let (_, b) = apart(&plain, &played).unwrap();
    assert!(b > 5.0, "{b}");
    assert_ne!(plain.versions, played.versions);
}

/// The page's own words after what `seam` looked at.
fn after_a_look(looked: &str, then: &str) -> Result<play::Song, String> {
    let text = format!(
        "(use \"rewriting\") (phrase theme (tune (1 4))) (phrase other (tune (5 4)))
(phrase peek {looked})
(song t (bpm 120) (key c major) (players (lead cello))
  (section 1 quiet (lead theme))
  (leading-in 1 peek)
  {then})"
    );
    song("t", &text, shelf).map_err(|e| e.to_string())
}

#[test]
fn what_is_defined_in_a_look_is_not_defined_after_it() {
    let ghost = "(section 1 full (rewrite theme as-written) (let ghost theme) (lead ghost))";
    let said = after_a_look(
        ghost,
        "(rewrite other as-written) (section 1 full (lead ghost))",
    );
    assert!(said.is_err_and(|e| e.contains("no word `ghost`")));
    // (And the page's own phrase is the page's, though another by its name was
    // put before it.)
    let shadowed = "(section 1 full (rewrite theme (moved 1)) (let theme 0) (lead other))";
    let (s, plain) = (
        after_a_look(shadowed, "(section 1 full (lead theme))").unwrap(),
        after_a_look(
            "(section 1 full (lead other))",
            "(section 1 full (lead theme))",
        )
        .unwrap(),
    );
    assert_eq!(heard(&s), heard(&plain));
    assert!(s.versions.is_empty());
}

#[test]
fn a_look_that_is_refused_leaves_everything_as_it_was() {
    let mut ev = Eval::new(Box::new(shelf));
    ev.page = "t".into();
    let here = Here {
        names: Rc::new(Names::default()),
        world: Rc::new(World::default()),
    };
    ev.learn(WORDS, &here).unwrap();
    ev.text("t", "(phrase theme (tune (1 4)))", &here).unwrap();
    let names = |ev: &Eval| {
        let theme = here.names.get("theme").map(|v| match v {
            eval::Value::Phrase(p) => p.0.to_string(),
            _ => "no phrase".into(),
        });
        let all = (ev.song.versions.len(), ev.drawn.clone(), ev.takes.len());
        (
            theme,
            here.names.get("ghost").is_some(),
            all,
            ev.defined.len(),
        )
    };
    let before = names(&ev);
    let inside =
        "(phrase peek (par (rewrite theme (moved 1)))) (phrase odd (let ghost (between 0 9)))";
    ev.text("t", inside, &here).unwrap();
    let nodes = read(
        "t",
        "(let ghost (between 0 9)) (op crooked (x) here (let y x)) missing",
    )
    .unwrap();
    let said = ev.imagined(&here, |ev| {
        // (One look in another, the inner one done and the outer refused.)
        ev.imagined(&here, |ev| ev.eval(&nodes[1], &here))?;
        assert!(here.names.get("crooked").is_none());
        for n in &nodes {
            ev.eval(n, &here)?;
        }
        Ok(())
    });
    assert!(said.is_err());
    assert_eq!(names(&ev), before);
    assert!(here.names.get("crooked").is_none() && ev.said.is_empty() && ev.calls.is_empty());
}

#[test]
fn two_tapes_are_two_though_one_was_only_looked_at() {
    let text = "(op spin (src) h (reel 120 0 src))
(song t (bpm 120) (key c major) (players (drums kit))
  (section 1 full (drums (grid (kick \"X---------------\"))))
  (leading-in 4 (section 1 full (drums (spin (grid (kick \"X---------------\"))))))
  (section 1 full (drums (spin (grid (snare \"X---------------\"))))))";
    let s = song("t", text, shelf).unwrap();
    let decks = play::score(&s).unwrap().0;
    let decks = decks.parts().iter();
    assert_eq!(
        decks.filter(|p| matches!(p.1, Part::Tape { .. })).count(),
        2
    );
}

/// Who sounds from when to when, as it is heard.
fn sounding(s: &play::Song, who: &str) -> Vec<(f64, f64, f32)> {
    (s.music.events.iter())
        .filter(|e| e.part.as_deref() == Some(who))
        .filter_map(|e| match e.what {
            What::Note { pitch, .. } => {
                Some((e.at.to_f64(), e.at.to_f64() + e.len.to_f64(), pitch))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_beat_of_a_seam_is_a_beat_in_every_metre() {
    let of = |keep: &str, seam: &str| {
        let text = format!(
            "(song t (bpm 120) (key c major) (meter {keep}) (players (lead cello))
  (section 2 quiet (lead (hold 1))) {seam} (section 2 full (lead (hold 5))))"
        );
        song("t", &text, shelf).map_err(|e| e.to_string())
    };
    for (keep, bar) in [("1", 1.0), ("3/4", 0.75), ("7/8", 0.875)] {
        let line = 2.0 * bar;
        // Four beats before the line, whole, and on it.
        let s = of(keep, "(leading-in 4 (lead (tune (3 2) (4 2))))").unwrap();
        let own = sounding(&s, "lead");
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        let [old, one, two, new] = own[..] else {
            panic!("{keep}: {own:?}");
        };
        assert!(near(old.1, line - 1.0), "{keep}: {own:?}");
        assert!(
            near(one.0, line - 1.0) && near(one.1, line - 0.5),
            "{keep}: {own:?}"
        );
        assert!(
            near(two.0, line - 0.5) && near(two.1, line),
            "{keep}: {own:?}"
        );
        assert!(near(new.0, line), "{keep}: {own:?}");
        // Held for four beats over it, and they come in after that.
        let s = of(keep, "(held-over 4 lead)").unwrap();
        let own = sounding(&s, "lead");
        assert!(near(own[0].1, line + 1.0), "{keep}: {own:?}");
        assert!(near(own[1].0, line + 1.0), "{keep}: {own:?}");
        // No further than the scenes it joins.
        let far = of(keep, "(held-over 12 lead)");
        assert!(far.is_err_and(|e| e.contains("no further")), "{keep}");
        let far = of(keep, "(leading-in 12 (lead (tune (3 12))))");
        assert!(far.is_err_and(|e| e.contains("no further")), "{keep}");
    }
}

#[test]
fn a_swell_begins_with_a_song_and_a_stop_near_a_line_stops() {
    let of = |text: &str| song("t", text, shelf).unwrap();
    let s = of("(song t (bpm 120) (key c major) (players (lead cello))
  (section 1 quiet) (growing-in 4 (lead (hold 1))) (section 1 full (lead (hold 3))))");
    let own = &faders(&s)[0].1;
    assert!(at(own, 0.01) < at(own, 0.99) - 20.0, "{own:?}");
    // A bar of three, and a stop of two beats in it, a beat after its line.
    let s = of(
        "(song t (bpm 240) (key c major) (meter 3/4) (players (lead cello))
  (section 1 full (lead (hold 1))) (section 1 quiet (lead (hold 2))) (only-left 2)
  (section 1 full (lead (hold 3))) (section 1 full (lead (hold 3))))",
    );
    let own = &faders(&s)[0].1;
    assert!(at(own, 0.95) > -40.0 && at(own, 1.1) < -80.0, "{own:?}");
    let desk = play::score(&s).unwrap().0.chart.desk;
    let hall: Vec<_> = (desk.room_decay.points().iter())
        .map(|p| (p.0.to_f64(), p.1))
        .collect();
    assert!(at(&hall, 0.98) > 1.0 && at(&hall, 1.02) < 1.0, "{hall:?}");
}

#[test]
fn what_is_turned_in_a_seam_is_turned() {
    let text = "(song t (bpm 120) (key c major) (players (lead cello))
  (section 2 quiet (lead (shaped bow-force (shape (0.6 1.6)) (hold 1))))
  (leading-in 1 (lead (tune (1 1 (vibrato 2)))))
  (section 1 full (lead (hold 3))))";
    let s = song("t", text, shelf).unwrap();
    let turns: Vec<_> = (s.music.events.iter())
        // (What a note says of itself is in the note.)
        .flat_map(|e| [vec![e.clone()], crate::vau::turned::own(e)].concat())
        .filter_map(|e| match &e.what {
            What::Turn { word, to, .. } => {
                Some((word.to_string(), e.at.to_f64(), e.len.to_f64(), *to))
            }
            _ => None,
        })
        .collect();
    let own = |w: &str| {
        turns
            .iter()
            .filter(|t| t.0 == w)
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(
        own("vibrato"),
        [("vibrato".into(), 1.75, 0.25, Some((2.0, 2.0)))]
    );
    // (And what the old scene turned is let go there.)
    assert!(
        own("bow-force").iter().all(|t| t.1 + t.2 <= 1.75 + 1e-9),
        "{turns:?}"
    );
}

#[test]
fn every_way_is_heard_at_the_line_and_nowhere_else() {
    let plain = sung(&page("", ""));
    // (The loud scene is bars 4 to 12.)
    for (way, from, to) in [
        ("(upbeat 2 lead)", 3.5, 4.0),
        ("(already 1 drums)", 3.75, 4.0),
        ("(goes-ahead 4 drums bass)", 3.0, 4.0),
        ("(already 2 bass drums)", 3.5, 4.0),
        ("(closing-in 4 drums)", 3.0, 4.0),
        ("(swells 4 lead)", 3.0, 4.0),
        ("(calls 2 lead)", 3.5, 4.0),
        ("(stop-short 1)", 3.75, 4.0),
        ("(hinge 4 held)", 3.0, 5.0),
    ] {
        let s = sung(&page(&format!("(seam calm drop {way})"), ""));
        let Some((a, b)) = apart(&plain, &s) else {
            panic!("{way}: nobody hears it");
        };
        assert!(a >= from - 0.02 && b <= to + 0.02, "{way}: {a} to {b}");
    }
    for (way, from, to) in [
        ("(leans 2 5 held)", 11.0, 12.0),
        ("(lands 4 drums bass)", 12.0, 13.0),
        ("(stays-on 2 drums)", 12.0, 12.5),
        ("(hinge 4 lead)", 11.0, 13.0),
        ("(stop-short 2 lead)", 11.0, 12.0),
        ("(leaves-early 2 bass)", 11.5, 12.0),
    ] {
        let s = sung(&page("", &format!("(seam drop calm {way})")));
        let Some((a, b)) = apart(&plain, &s) else {
            panic!("{way}: nobody hears it");
        };
        assert!(a >= from - 0.02 && b <= to + 0.02, "{way}: {a} to {b}");
    }
}

/// A guitar may be in the riff to come for a beat or two: whatever a seam gives it
/// to strike before a line it strikes in the last two beats, or there is nothing
/// left to come.
fn a_riff_is_given_away(text: &str) -> Option<String> {
    let bare = written(&without(text, None).0).unwrap();
    let s = written(text).unwrap();
    // (By step and pitch, in a bar from there.)
    let struck = |s: &play::Song, who: &str, from: f64| -> std::collections::BTreeSet<(i64, i64)> {
        (s.music.events.iter())
            .filter(|e| e.part.as_deref() == Some(who))
            .filter_map(|e| match e.what {
                What::Note { pitch, .. } => Some((
                    ((e.at.to_f64() - from) * 16.0).round() as i64,
                    (pitch * 100.0).round() as i64,
                )),
                _ => None,
            })
            .filter(|n| (0..16).contains(&n.0))
            .collect()
    };
    for line in edges(&s).iter().skip(1) {
        for who in ["guitars", "twin"] {
            let own = struck(&bare, who, line - 1.0);
            let given = struck(&s, who, line - 1.0);
            if let Some(n) = given.difference(&own).find(|n| n.0 < 8) {
                let bar = line + 1.0;
                return Some(format!(
                    "{who} are in bar {bar} from step {} before it",
                    n.0
                ));
            }
        }
    }
    None
}

#[test]
fn iron_gives_no_riff_away() {
    let all = pages("living", "iron", 60);
    let wrong: Vec<_> = (all.iter())
        .filter_map(|(n, text)| Some(format!("{n}: {}", a_riff_is_given_away(text)?)))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // Planted: what the listener was given, wherever such a line stands: the riff
    // of a drop or of a climb all through the bar before it, by both or by one.
    let mut planted = std::collections::BTreeMap::new();
    for (n, text) in all.iter().take(30) {
        for (at, printed) in [
            ("opening drop", "(closing-in 4 break guitars twin)"),
            ("air climb", "(closing-in 4 break guitars twin)"),
            (
                "air climb",
                "(goes-ahead 4 twin) (swells 4 break) (leaves-early 4 bass)",
            ),
        ] {
            // (An opening may have the riff already.)
            let opens = text.split("(phrase ").find(|p| p.starts_with("opening "));
            if at.starts_with("opening") && opens.is_none_or(|p| p.contains("(guitars ")) {
                continue;
            }
            let Some(from) = text.find(&format!("(seam {at}")) else {
                continue;
            };
            let whole = lists(&text[from..])[0];
            let spoilt = text.replacen(whole, &format!("(seam {at} {printed})"), 1);
            let said = a_riff_is_given_away(&spoilt);
            assert!(said.is_some(), "{n}: {at} {printed}");
            *planted.entry((at, printed)).or_insert(0) += 1;
        }
    }
    assert!(
        planted.len() == 3 && planted.values().all(|k| *k > 2),
        "{planted:?}"
    );
}

/// Whoever plays in a seam is lit there, by name and for as long: a page shows
/// where they are though nobody else sounds.
#[test]
fn who_plays_in_a_seam_is_lit_there() {
    let text = page("(seam calm drop (upbeat 2 lead) (stop-short 1 lead))", "");
    let p = piece_of("living", 0, text).unwrap();
    let row =
        |l: &Lit| p.page.lines().nth(l.line as usize - 1).unwrap()[l.col as usize - 1..].to_owned();
    let lit: Vec<(f64, f64)> = (p.lit.iter())
        .filter(|l| l.version.is_none() && row(l).starts_with("(seam "))
        .filter(|l| l.who.as_deref() == Some("lead"))
        .map(|l| (l.from, l.to))
        .collect();
    assert_eq!(lit, [(3.5, 4.0)]);
}

/// Hand over hand: one lets go and all the others end the scene; one has begun
/// the next, with the first of it, while they do.
#[test]
fn one_lets_go_and_one_goes_ahead() {
    let struck = |s: &play::Song, who: &str, from: f64, to: f64| -> Vec<f64> {
        let mut all: Vec<f64> = (s.music.events.iter())
            .filter(|e| e.part.as_deref() == Some(who))
            .filter(|e| matches!(e.what, What::Note { .. } | What::Hit { .. }))
            .map(|e| e.at.to_f64())
            .filter(|t| (from..to).contains(t))
            .map(|t| t - from)
            .collect();
        all.sort_by(f64::total_cmp);
        all
    };
    let plain = sung(&page("", ""));
    let s = sung(&page("", "(seam drop calm (leaves-early 4 bass))"));
    assert!(!struck(&plain, "bass", 11.0, 12.0).is_empty());
    assert!(struck(&s, "bass", 11.0, 12.0).is_empty());
    for who in ["drums", "lead"] {
        assert_eq!(struck(&s, who, 11.0, 12.0), struck(&plain, who, 11.0, 12.0));
    }
    let s = sung(&page("(seam calm drop (goes-ahead 4 bass))", ""));
    assert_eq!(struck(&s, "bass", 3.0, 4.0), struck(&s, "bass", 4.0, 5.0));
    assert!(!struck(&s, "bass", 3.0, 4.0).is_empty());
    assert_eq!(
        struck(&s, "held", 3.0, 4.0),
        struck(&plain, "held", 3.0, 4.0)
    );
}

#[test]
fn an_upbeat_comes_to_the_tune_by_its_own_notes() {
    let s = sung(&page("(seam calm drop (upbeat 2 lead))", ""));
    let sung: Vec<f32> = (s.music.events.iter())
        .filter(|e| e.part.as_deref() == Some("lead"))
        .filter(|e| (3.5..4.9).contains(&e.at.to_f64()))
        .filter_map(|e| match e.what {
            What::Note { pitch, .. } => Some(pitch),
            _ => None,
        })
        .collect();
    // (5 | 3 4 3 1: the first four after it, last first, and it.)
    let [a, b, c, d, first, second, ..] = sung[..] else {
        panic!("{sung:?}");
    };
    assert_eq!([d, c, b], [second, sung[6], sung[7]], "{sung:?}");
    assert!(a < first, "{sung:?}");
}

#[test]
fn what_is_held_over_the_line_is_in_the_chord_it_is_held_into() {
    let s = sung(&page("(seam calm drop (hinge 4 held))", ""));
    let over: Vec<&Event> = (s.music.events.iter())
        .filter(|e| e.at.to_f64() < 4.0 && e.at.to_f64() + e.len.to_f64() > 4.01)
        .collect();
    assert!(!over.is_empty());
    let home = s.music.events.iter().find_map(|e| match e.what {
        What::Stands(c) if e.at == Q::bars(4) => Some(c),
        _ => None,
    });
    for e in &over {
        let What::Note { pitch, .. } = e.what else {
            panic!("{e:?}");
        };
        assert!(home.is_some_and(|c| c.has(pitch)), "{pitch}");
        assert_eq!(e.at.plus(e.len).unwrap(), Q::bars(5));
    }
}

/// The last word of a bass that wobbles: held over the line, its mouth slower
/// from beat to beat, and only there. Who has no mouth to open is told so.
#[test]
fn a_wobble_runs_down_over_the_line() {
    let of = |way: &str| {
        page("", &format!("(seam drop calm {way})"))
            .replace("(bass bassgtr)", "(bass smooth-wobble)")
            .replace(
                "(bass (loop low-line))",
                "(bass (loop (wobbled (rates 3) (low (low (tune (1 4)))))))",
            )
    };
    let s = song("t", &of("(runs-down 4 bass)"), shelf).unwrap_or_else(|e| panic!("{e}"));
    let swings = |s: &play::Song, from: f64| -> Vec<(f64, f64)> {
        let mut all: Vec<_> = (s.music.events.iter())
            .filter(|e| e.part.as_deref() == Some("bass"))
            .filter_map(|e| match e.what {
                What::Sway { period, .. } if e.at.to_f64() >= from => {
                    Some((e.at.to_f64(), 0.25 / period.to_f64()))
                }
                _ => None,
            })
            .collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all
    };
    assert_eq!(
        swings(&s, 12.0),
        [(12.0, 4.0), (12.25, 2.0), (12.5, 1.0), (12.75, 1.0)]
    );
    // Before the line it is as it was.
    let plain = song("t", &of("(hinge 4 bass)"), shelf).unwrap();
    // (And half as hard from the line on, as what is only held is not.)
    let level = |s: &play::Song, t: f64| {
        let all = faders(s);
        at(&all.iter().find(|f| f.0 == "bass").unwrap().1, t)
    };
    for t in [12.05, 12.5, 12.9] {
        let under = level(&plain, t) - level(&s, t);
        assert!((under - 6.0).abs() < 0.1, "{t}: {under}");
    }
    assert!((level(&plain, 11.5) - level(&s, 11.5)).abs() < 0.01);
    assert!(swings(&plain, 12.0).is_empty());
    let before = |s: &play::Song| {
        let mut all = swings(s, 0.0);
        all.retain(|x| x.0 < 12.0);
        all
    };
    assert_eq!(before(&s), before(&plain));
    // (Its note is not in the chord there: at the line it steps to the root.)
    let mut own: Vec<(f64, f64, f32)> = (s.music.events.iter())
        .filter(|e| e.part.as_deref() == Some("bass"))
        .filter_map(|e| match e.what {
            What::Note { pitch, .. } => {
                Some((e.at.to_f64(), e.at.plus(e.len).unwrap().to_f64(), pitch))
            }
            _ => None,
        })
        .collect();
    own.sort_by(|a, b| a.0.total_cmp(&b.0));
    let [.., last, over] = own[..] else {
        panic!("{own:?}");
    };
    assert_eq!((last.0, last.1), (11.0, 12.0), "{own:?}");
    assert_eq!((over.0, over.1), (12.0, 13.0), "{own:?}");
    assert_eq!(over.2 as i32 % 12, 2, "{own:?}");
    assert!(play::score(&s).is_ok());
    // (Longer than its rates: the last of them goes on. Shorter: so many.)
    let long = song("t", &of("(runs-down 8 bass)"), shelf).unwrap();
    assert_eq!(swings(&long, 12.0).len(), 4);
    let short = song("t", &of("(runs-down 2 bass)"), shelf).unwrap();
    assert_eq!(swings(&short, 12.0), [(12.0, 4.0), (12.25, 2.0)]);
    let lead = song("t", &of("(runs-down 4 lead)"), shelf).unwrap();
    let said = play::score(&lead).err().map(|e| e.0).unwrap_or_default();
    assert!(
        said.contains("lead has no mouth to open and shut"),
        "{said}"
    );
}

/// A last blow rings out: nobody hears it end, nor the fader come back up while
/// nobody plays; and whoever stays on for a while does not fade at all.
#[test]
fn a_blow_over_the_line_rings_out() {
    let of = |way: &str| {
        let text = page("", &format!("(seam drop calm {way})"));
        let s = sung(&text.replace("\n calm)", "\n calm drop)"));
        let all = faders(&s);
        let own = |who: &str| all.iter().find(|f| f.0 == who).unwrap().1.clone();
        (own("bass"), own("drums"))
    };
    let (bass, drums) = of("(lands 4 drums bass)");
    let (plain, _) = of("(stays-on 4 drums bass)");
    let over = |line: &[(f64, f32)], t: f64| at(line, t) - at(line, 11.5);
    assert!(over(&bass, 12.02).abs() < 1.0, "{bass:?}");
    assert!((over(&bass, 12.5) + 15.0).abs() < 1.0, "{bass:?}");
    for t in [12.99, 13.2, 14.0, 15.9] {
        assert!(over(&bass, t) < -29.0, "{t}: {bass:?}");
    }
    // (And then they are as loud as that scene is.)
    assert!((at(&bass, 16.02) - at(&bass, 20.0)).abs() < 0.5, "{bass:?}");
    // It is gone where its note ends, and that is where the chord changes, if the
    // new one has it not.
    let text = page("", "(seam drop calm (lands 8 bass))").replace("(6 1) (4 1)", "(2 1) (4 1)");
    let s = sung(&text);
    let own = |e: &&Event| e.part.as_deref() == Some("bass") && e.at >= Q::bars(12);
    let ends = s.music.events.iter().filter(own).filter_map(|e| {
        let note = matches!(e.what, What::Note { .. });
        note.then(|| e.at.plus(e.len).unwrap())
    });
    assert_eq!(ends.max(), Some(Q::bars(13)));
    let all = faders(&s);
    let line = &all.iter().find(|f| f.0 == "bass").unwrap().1;
    assert!(over(line, 12.98) < -29.0, "{line:?}");
    // (A cymbal rings as it does.)
    for t in [12.02, 12.5, 12.9] {
        assert!(over(&drums, t).abs() < 0.5, "{t}: {drums:?}");
        assert!(over(&plain, t).abs() < 0.5, "{t}: {plain:?}");
    }
}

#[test]
fn a_short_scene_has_short_seams() {
    // (Scenes of a bar, in four, in three and in seven eighths; and a seam that
    // asks for eight beats on both sides of the line.)
    for keep in ["1", "3/4", "7/8"] {
        let text = page("(seam calm drop (swells 8 lead) (hinge 8 held))", "")
            .replace("(section 4 ", "(section 1 ")
            .replace("(section 8 ", "(section 1 ")
            .replace(" (at 5 (rewrite theme (moved 1)))", "")
            .replace("\n calm)", "\n calm calm calm calm calm calm)")
            .replace("(bpm 120)", &format!("(bpm 120) (meter {keep})"));
        let s = sung(&text);
        assert!(play::score(&s).is_ok(), "{keep}");
    }
}

#[test]
fn a_seam_is_a_phrase_and_can_be_rewritten() {
    let text = page("crossing (rewrite crossing (put-for 'drums 'bass))", "")
        .replace(
            "(phrase way",
            "(phrase crossing (seam calm drop (already 2 drums)))\n(phrase way",
        )
        .replace("\n calm)", "\n calm crossing drop)");
    let s = sung(&text);
    let early = |who: &str, line: f64| {
        let own = |e: &&Event| e.part.as_deref() == Some(who) && e.at.to_f64() < line;
        let from = s.music.events.iter().filter(own).map(|e| e.at.to_f64());
        from.filter(|t| *t >= line - 0.55).count()
    };
    assert!(early("drums", 4.0) > 0 && early("bass", 4.0) == 0);
    assert!(early("drums", 16.0) == 0 && early("bass", 16.0) > 0);
}

#[test]
fn a_seam_after_the_last_scene_is_refused() {
    let text = page("", "").replace("\n calm)", "\n calm (seam calm drop (stop-short 1)))");
    let why = song("t", &text, shelf).unwrap_err().to_string();
    assert!(why.contains("between two sections"), "{why}");
}

#[test]
fn a_stop_is_a_stop_and_the_hall_has_died_away_by_its_end() {
    let s = sung(&page("(seam calm drop (stop-short 1))", ""));
    for (who, line) in faders(&s) {
        if who == "held" {
            assert!(at(&line, 3.9) < -80.0, "{who} {line:?}");
        }
        assert!(at(&line, 4.01) > -40.0, "{who} {line:?}");
    }
    let desk = play::score(&s).unwrap().0.chart.desk;
    let tail = |t: f64| {
        let line: Vec<(f64, f32)> = (desk.room_decay.points().iter())
            .map(|p| (p.0.to_f64(), p.1))
            .collect();
        at(&line, t)
    };
    // (A beat at 120 is half a second.)
    assert!(tail(3.9) < 0.5, "{}", tail(3.9));
    assert!(tail(3.7) > 1.0 && tail(5.0) > 1.0);
}

// ---- The pages that have seams ----------------------------------------

/// Pages of a style whose scenes are joined by seams. (`living` draws its kinds
/// itself: of its songs those of that kind. A page that is refused says why.)
fn pages(genre: &str, style: &str, many: usize) -> Vec<(u64, String)> {
    pages_from(genre, style, 0, many)
}

/// The same, but for so many before them.
fn pages_from(genre: &str, style: &str, before: usize, many: usize) -> Vec<(u64, String)> {
    let own = |n: u64| {
        if genre != "living" {
            return Some((n, page_as(genre, style, n).unwrap()));
        }
        let text = super::super::page(genre, n).unwrap();
        (text.contains(&format!("(style {style})"))).then_some((n, text))
    };
    // (What a living song is, only its page says.)
    let (from, skip) = match genre {
        "living" => (97_000, before),
        _ => (97_000 + before as u64, 0),
    };
    (from..).filter_map(own).skip(skip).take(many).collect()
}

/// The lines of a page's song.
pub(super) fn lines(text: &str) -> Vec<String> {
    let trees = read::read("page", text).unwrap();
    let song = trees.iter().find(|t| t.head() == Some("song")).unwrap();
    let own = song.list().unwrap().iter().skip(2);
    // (Of what goes round, once round.)
    let round = |l: &read::Node| match (l.head(), l.list()) {
        (Some("until"), Some([_, _, _, lines @ ..])) => lines.to_vec(),
        _ => vec![l.clone()],
    };
    own.flat_map(round).map(|l| l.to_string()).collect()
}

/// Its seams, each by its ways alone, and the empty text where two scenes have
/// none between them.
fn ways(text: &str) -> Vec<String> {
    let (mut out, mut seam, mut was) = (Vec::new(), String::new(), String::new());
    for l in lines(text) {
        if l.starts_with("(seam ") {
            // (One at the end of what goes round goes to its beginning.)
            if !seam.is_empty() {
                out.push(std::mem::take(&mut seam));
            }
            seam = l.splitn(4, ' ').nth(3).unwrap_or_default().to_owned();
        } else if !l.starts_with('(') {
            // (A bar of nobody is a seam itself.)
            if was.starts_with("hanging") || l.starts_with("hanging") {
                out.push(format!("(nobody from {was} to {l})"));
            } else if !was.is_empty() {
                out.push(std::mem::take(&mut seam));
            }
            was = l;
        }
    }
    out
}

/// What is wrong with how a song goes from scene to scene, by its page.
fn told_apart(ways: &[String]) -> Result<(), String> {
    if let Some(k) = ways.windows(2).position(|w| w[0] == w[1]) {
        return Err(format!("{} twice running", ways[k]));
    }
    let bare = ways.iter().filter(|w| w.is_empty()).count();
    if 4 * bare > ways.len() {
        return Err(format!("{bare} of {} have nothing", ways.len()));
    }
    let mut kinds = ways.to_vec();
    kinds.sort();
    kinds.dedup();
    if 2 * kinds.len() < ways.len() {
        return Err(format!("{} ways for {} seams", kinds.len(), ways.len()));
    }
    Ok(())
}

/// The page without its `k`-th seam (all of them: none), and what that is.
pub(super) fn without(text: &str, k: Option<usize>) -> (String, Option<String>) {
    let mut out = String::new();
    let mut rest = text;
    let mut nth = 0;
    let mut found = None;
    while let Some(at) = rest.find("(seam ") {
        let mut deep = 0;
        let end = (rest[at..].char_indices())
            .find(|(_, c)| {
                deep += i32::from(*c == '(') - i32::from(*c == ')');
                deep == 0
            })
            .map_or(rest.len(), |(i, _)| at + i + 1);
        out.push_str(&rest[..at]);
        if k.is_none_or(|k| k == nth) {
            let said = rest[at..end].split_whitespace().collect::<Vec<_>>();
            found = Some(said.join(" "));
        } else {
            out.push_str(&rest[at..end]);
        }
        rest = &rest[end..];
        nth += 1;
    }
    out.push_str(rest);
    (out, found)
}

/// Where the song's sections begin.
fn edges(s: &play::Song) -> Vec<f64> {
    let sections = |e: &&Event| matches!(e.what, What::Section { .. });
    (s.music.events.iter().filter(sections))
        .map(|e| e.at.to_f64())
        .collect()
}

/// The song of a page as it is written: whoever plays from their breath takes
/// it elsewhere when there is a note more.
fn written(text: &str) -> Result<play::Song, read::Fault> {
    super::super::as_written("page", text, shelf)
}

/// The lists that stand in this text one after another, not those in them.
fn lists(text: &str) -> Vec<&str> {
    let (mut out, mut deep, mut from) = (Vec::new(), 0, 0);
    for (i, c) in text.char_indices() {
        match c {
            '(' => {
                if deep == 0 {
                    from = i;
                }
                deep += 1;
            }
            ')' => {
                deep -= 1;
                if deep == 0 {
                    out.push(&text[from..=i]);
                }
            }
            _ => {}
        }
    }
    out
}

/// Every way of every seam is heard, each at a line and nowhere else: what is
/// not, all of it.
fn each_is_heard(text: &str) -> Result<(), String> {
    let s = written(text).map_err(|e| e.to_string())?;
    let (lines, with) = (edges(&s), heard(&s));
    let mut wrong = Vec::new();
    for k in 0.. {
        let (other, Some(said)) = without(text, Some(k)) else {
            break;
        };
        let mut others = vec![(other, said.clone())];
        // (And each of its ways by itself: the seam as it is, but for that.)
        let at = text.match_indices("(seam ").nth(k).unwrap().0;
        let whole = lists(&text[at..])[0];
        let ways = lists(&whole[1..whole.len() - 1]);
        for way in ways.iter().filter(|_| ways.len() > 1) {
            let less = text[at..].replacen(way, "", 1);
            others.push((format!("{}{less}", &text[..at]), format!("{way} in {said}")));
        }
        for (other, said) in others {
            let plain = written(&other).map_err(|e| e.to_string())?;
            if apart(&plain, &s).is_none() {
                wrong.push(format!("{said} is not heard"));
                continue;
            }
            // (One that goes round is heard at a line each time.)
            let bare = heard(&plain);
            let near = |at: f64| (lines.iter()).any(|t| at >= t - 2.1 && at <= t + 2.1);
            let far = (with.symmetric_difference(&bare))
                .map(|x| x.0 as f64 / 768.0)
                .find(|at| !near(*at));
            if let Some(at) = far {
                wrong.push(format!("{said} is heard at {at}"));
            }
        }
    }
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(wrong.join("\n"))
    }
}

const SINGERS: [&str; 3] = ["lead", "upper", "other"];

/// Nobody's tune loses its last note to a seam, nor its first.
fn tunes_are_whole(text: &str) -> Result<(), String> {
    let s = written(text).map_err(|e| e.to_string())?;
    let plain = written(&without(text, None).0).map_err(|e| e.to_string())?;
    // (As long as they sound: a stop is the end of them.)
    let notes = |s: &play::Song| -> Vec<(String, f64, f64, f32)> {
        let stops: Vec<(f64, f64)> = (s.music.events.iter())
            .filter(|e| e.what == What::Hush)
            .map(|e| (e.at.to_f64(), e.at.to_f64() + e.len.to_f64()))
            .collect();
        (s.music.events.iter())
            .filter_map(|e| match (&e.what, e.part.as_deref()) {
                (What::Note { pitch, .. }, Some(who)) if SINGERS.contains(&who) => {
                    let (at, mut len) = (e.at.to_f64(), e.len.to_f64());
                    for (from, to) in &stops {
                        if at < *to && at + len > *from {
                            len = (from - at).max(0.0);
                        }
                    }
                    Some((who.to_owned(), at, len, *pitch))
                }
                _ => None,
            })
            .collect()
    };
    let have = notes(&s);
    for n in notes(&plain) {
        let same = |m: &&(String, f64, f64, f32)| {
            m.0 == n.0 && (m.1 - n.1).abs() < 1e-6 && m.3 == n.3 && m.2 >= n.2 - 0.02
        };
        if !have.iter().any(|m| same(&m)) {
            let lines = edges(&s);
            let edge = lines.partition_point(|t| *t <= n.1 + 0.01);
            let near: Vec<_> = have
                .iter()
                .filter(|m| m.0 == n.0 && (m.1 - n.1).abs() < 0.3)
                .collect();
            return Err(format!(
                "{n:?} is lost, between lines {:?}; there is {near:?}",
                &lines[edge.saturating_sub(1)..(edge + 1).min(lines.len())]
            ));
        }
    }
    Ok(())
}

/// What is the same in how forty songs go, if too much is.
fn told_from_each_other(all: &[Vec<String>]) -> Result<(), String> {
    let mut each = std::collections::BTreeSet::new();
    let mut last: std::collections::BTreeMap<&str, usize> = Default::default();
    for song in all {
        if !each.insert(song) {
            return Err(format!("two songs go {song:#?}"));
        }
        // (The line before the finale is the last but one: after it comes the end.)
        let before = song.len().checked_sub(2).and_then(|k| song.get(k));
        *last.entry(before.map_or("", |w| w)).or_default() += 1;
    }
    match last.iter().max_by_key(|l| l.1) {
        Some((way, n)) if 5 * n > 2 * all.len() => {
            Err(format!("{way} before the finale of {n} of {}", all.len()))
        }
        _ => Ok(()),
    }
}

/// What a seam gives anybody to play is on the chords that stand there, before its
/// line and after it: a note of the hands or the low end is in them for as long as
/// it sounds, a long one that is sung as it is struck. (One only held longer is
/// asked from the line on; who sings may hang.)
fn seams_are_on_the_chords(text: &str, books: fn(&str) -> Option<String>) -> Result<(), String> {
    let of = |text: &str| super::super::as_written("page", text, books).map_err(|e| e.to_string());
    let (s, plain) = (of(text)?, of(&without(text, None).0)?);
    let notes = |s: &play::Song| -> Vec<(Event, String, f32, f64, f64)> {
        (s.music.events.iter())
            .filter_map(|e| match (&e.what, e.part.as_deref()) {
                (What::Note { pitch, .. }, Some(who)) => {
                    let at = e.at.to_f64();
                    Some((e.clone(), who.to_owned(), *pitch, at, at + e.len.to_f64()))
                }
                _ => None,
            })
            .collect()
    };
    let mut chords: Vec<_> = (s.music.events.iter())
        .filter_map(|e| match e.what {
            What::Stands(c) => Some((e.at.to_f64(), c)),
            _ => None,
        })
        .collect();
    chords.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (had, lines) = (notes(&plain), edges(&s));
    for (e, who, pitch, at, end) in notes(&s) {
        let same = had.iter().filter(|h| h.1 == who && h.2 == pitch);
        let own = same.filter(|h| h.3 <= at + 1e-6 && h.4 > at);
        let own = own.map(|h| h.4).reduce(f64::max);
        let sings = SINGERS.contains(&who.as_str());
        // (A stroke of the scene before may ring to its line.)
        let over = |o: f64| lines.iter().copied().find(|l| *l > o - 1e-6 && *l < end);
        let from = own.map_or(at, |o| over(o).unwrap_or(o));
        let passes = e.len < Q::ratio::<1, 4>() || !super::super::ground::Ground::leans(e.at, &e);
        if from > end - 0.03 || sings && (own.is_some() || passes) {
            continue;
        }
        // (A chord that leans home is meant to be another; and a note that slides home is
        // on the chord where it comes to.)
        let k = lines.partition_point(|l| *l <= at + 1e-6);
        let seam = seam_before(text, k).unwrap_or_default();
        let ways = lists(seam.get(1..).unwrap_or_default());
        let way = |name: &str| (ways.iter()).find(|w| w.starts_with(name) && w.contains(&who));
        let before_it = own.is_none() && lines.get(k).is_some_and(|l| at > l - 1.01);
        if before_it && way("(leans ").is_some() {
            continue;
        }
        if before_it && let Some(w) = way("(slides ") {
            let from: f32 = w.split(' ').nth(2).unwrap().parse().unwrap();
            let c = chords.partition_point(|c| c.0 <= lines[k] + 1e-6).max(1) - 1;
            if !chords[c].1.has(pitch - from) {
                let home = pitch - from;
                return Err(format!(
                    "{who} slides to {home} over {:?}; {seam}",
                    chords[c]
                ));
            }
            continue;
        }
        let to = if sings { from + 1e-6 } else { end - 0.03 };
        let first = chords
            .partition_point(|c| c.0 <= from + 1e-6)
            .saturating_sub(1);
        let there = chords[first..].iter().take_while(|c| c.0 < to);
        if let Some(c) = there.clone().find(|c| !c.1.has(pitch)) {
            return Err(format!(
                "{who} plays {pitch} from {from} to {end} over {c:?}; {seam}"
            ));
        }
    }
    Ok(())
}

/// Planted: they play what is written, whatever chord is there. (An 808 copied the
/// coming bar a bar early; a growl held a c# under the chord of f; a second voice
/// called its tune half a bar long beside the chord; a riff that comes home on its
/// scene's way was early on the chords it came from.)
#[test]
fn who_is_beside_the_chords_is_caught() {
    let as_it_is = |book: &str| {
        let text = shelf(book)?.replace("(sung-over ", "(free (only-for ");
        let text = text.replace(
            "(taken-over ,scene ,@others)",
            "(free (only-for ,scene ,@others))",
        );
        let text = text.replace(",scene ,@singers)", ",scene ,@singers))");
        let text = text.replace(",new ,(nth coming 1))", ",new ,(nth coming 1)))");
        Some(text.replace("'(follows ,w)", "'(several ,w)"))
    };
    // (Neither scene's chords are the other's.)
    let of = |into: &str, out: &str| {
        page(into, out).replace(
            "(phrase calm (section 4 quiet 0.4 (over way) (held (loop (low way)))))",
            "(phrase other (chords (2 1) (6 1) (4 1) (2 1)))
(phrase calm (section 4 quiet 0.4 (over other) (held (loop (low other)))))",
        )
    };
    assert!(of("", "").contains("(over other)"));
    let away = |text: String| {
        text.replace(
            "(bass (loop low-line))",
            "(bass (loop (free (low (low (tune (3 2) (3 2)))))))",
        )
    };
    for text in [
        of("(seam calm drop (closing-in 4 bass))", ""),
        of("(seam calm drop (swells 4 bass))", ""),
        of("(seam calm drop (calls 4 lead))", ""),
        of("(seam calm drop (swells 4 lead))", ""),
        of("", "(seam drop calm (hinge 4 bass))"),
        of("", "(seam drop calm (lands 4 bass))"),
        away(of("(seam calm drop (already 2 bass))", "")),
        away(of("", "(seam drop calm (stays-on 4 bass))")),
    ] {
        let seam = without(&text, Some(0)).1.unwrap();
        assert_eq!(seams_are_on_the_chords(&text, shelf), Ok(()), "{seam}");
        assert!(seams_are_on_the_chords(&text, as_it_is).is_err(), "{seam}");
    }
}

/// Drill's 808 slides to the root of the chord that comes; to the step over it, it is
/// caught.
#[test]
fn a_slide_comes_home() {
    fn astray(book: &str) -> Option<String> {
        const HOME: &str = "(tune (,(begins-on here) ,beats hard";
        let text = shelf(book)?;
        if book != "seams" {
            return Some(text);
        }
        assert!(text.contains(HOME));
        Some(text.replace(HOME, "(tune (,(+ 1 (begins-on here)) ,beats hard"))
    }
    let sliding = pages("trap", "ukdrill", 40).into_iter();
    let sliding: Vec<_> = sliding
        .filter(|p| p.1.contains("(slides "))
        .take(5)
        .collect();
    assert_eq!(sliding.len(), 5);
    for (n, text) in sliding {
        assert_eq!(seams_are_on_the_chords(&text, shelf), Ok(()), "{n}");
        assert!(seams_are_on_the_chords(&text, astray).is_err(), "{n}");
    }
}

/// What goes round `until` it is long enough has a seam at its end, to its own
/// beginning: when it goes round no more, that seam and what was rewritten for
/// the scene that is not said are not done either.
#[test]
fn a_seam_to_a_scene_that_is_not_said_is_not_there() {
    let of = |last: &str| {
        let round = format!("(until 56 bars drop calm (rewrite theme (moved 1)) {last})");
        let text = page("", "").replace("\n calm)", &format!("\n calm {round} drop)"));
        sung(&text)
    };
    let (plain, with) = (of(""), of("(seam calm drop (already 2 drums))"));
    assert_eq!(plain.versions, with.versions);
    assert_eq!(edges(&plain), edges(&with));
    // It is heard at the end of each round but the last.
    let early = |s: &play::Song| -> Vec<bool> {
        let drums = |t: &f64| {
            let own = |e: &&Event| e.part.as_deref() == Some("drums");
            let mut at = s.music.events.iter().filter(own).map(|e| e.at.to_f64());
            at.any(|x| x >= t - 0.55 && x < t - 0.01)
        };
        let lines = edges(s);
        let calm = |k: &usize| lines[k + 1] - lines[*k] == 4.0;
        ((0..lines.len() - 1).filter(calm))
            .map(|k| drums(&lines[k + 1]))
            .collect()
    };
    assert!(early(&plain).iter().all(|x| !x), "{:?}", early(&plain));
    let heard = early(&with);
    assert!(heard.contains(&true), "{heard:?}");
    assert_eq!(heard.last(), Some(&false), "{heard:?}");
    // One that stands before it goes to its first scene, if that is said or not.
    let before = |n: u32| {
        let round = format!("(seam calm drop (already 2 drums)) (until {n} bars drop calm) drop)");
        sung(&page("", "").replace("\n calm)", &format!("\n calm {round}")))
    };
    assert!(before(24).music.len.0 > before(1).music.len.0);
    for n in [1, 24] {
        assert_eq!(early(&before(n)).get(1), Some(&true), "{n}");
    }
}

/// A page as its book wrote it: with no seam, and with every scene the seams have
/// given a name where it stood.
pub(super) fn unseamed(text: &str) -> String {
    const GIVEN: [&str; 12] = [
        "opening",
        "leaving",
        "first-climb",
        "second-climb",
        "hanging",
        "hanging-on",
        "hanging-still",
        "calm",
        "lull",
        "haze",
        "fog",
        "vale",
    ];
    let mut trees = read::read("page", &without(text, None).0).unwrap();
    let name = |t: &read::Node| -> Option<(String, read::Node)> {
        let (Some("phrase"), Some([_, name, scene])) = (t.head(), t.list()) else {
            return None;
        };
        let name = name.word().filter(|w| GIVEN.contains(w))?;
        (scene.head() == Some("section")).then(|| (name.to_owned(), scene.clone()))
    };
    let named: Vec<_> = trees.iter().filter_map(name).collect();
    trees.retain(|t| name(t).is_none());
    for t in &mut trees {
        if let (Some("song"), Some(lines)) = (t.head(), t.list()) {
            let there = |l: &read::Node| {
                let one = named.iter().find(|n| l.word() == Some(&*n.0));
                one.map(|n| n.1.clone())
            };
            let lines = lines.iter().map(|l| there(l).unwrap_or_else(|| l.clone()));
            *t = t.saying(read::Form::List(lines.collect()));
        }
    }
    read::page(&trees)
}

/// The seam before a song's `k`-th scene (the first is 0).
pub(super) fn seam_before(text: &str, k: usize) -> Option<String> {
    let scene = |l: &String| !l.starts_with('(') || l.starts_with("(section ");
    let trees = read::read("page", text).unwrap();
    let song = trees.iter().find(|t| t.head() == Some("song")).unwrap();
    let all = song.list().unwrap().get(2..).unwrap_or_default();
    let said = |l: &[read::Node]| l.iter().map(ToString::to_string).collect::<Vec<_>>();
    // (What goes round goes round as often as the song says.)
    let until = all.iter().position(|l| l.head() == Some("until"));
    let played = if let Some(at) = until {
        let (mut played, after) = (said(&all[..at]), said(&all[at + 1..]));
        let once = |l: &[String]| l.iter().filter(|l| scene(l)).count();
        let scenes = edges(&written(text).unwrap()).len() - once(&played) - once(&after);
        let round = said(&all[at].list().unwrap()[3..]);
        let mut many = 0;
        for l in round.iter().cycle() {
            if many == scenes {
                break;
            }
            many += usize::from(scene(l));
            played.push(l.clone());
        }
        [played, after].concat()
    } else {
        said(all)
    };
    let (mut seam, mut scenes) = (None, 0);
    for l in played {
        if l.starts_with("(seam ") {
            seam = Some(l);
        } else if scene(&l) {
            if scenes == k {
                return seam;
            }
            (seam, scenes) = (None, scenes + 1);
        }
    }
    None
}

/// A guitar's power chord, early, is root, fifth and root, the root nearest to where
/// it will be on the line; and over a chord whose fifth is not whole there is none.
#[test]
fn an_early_guitar_strikes_a_power_chord() {
    let of = |last: &str| -> Vec<f32> {
        let text = page("(seam calm drop (already 2 bass))", "")
            .replace("(bass bassgtr)", "(bass djent)")
            .replace("(5 1)))\n", &format!("({last} 1)))\n"))
            .replace(
                "(bass (loop low-line))",
                "(bass (loop (pulse \"X-------X-------\" (fifths (low (low way))))))",
            );
        assert!(text.contains("(fifths ") && text.contains(&format!("({last} 1)))")));
        let s = sung(&text);
        let at = |bar: Q| -> Vec<f32> {
            let mut all: Vec<f32> = (s.music.events.iter())
                .filter(|e| e.part.as_deref() == Some("bass") && e.at == bar)
                .filter_map(|e| match e.what {
                    What::Note { pitch, .. } => Some(pitch),
                    _ => None,
                })
                .collect();
            all.sort_by(f32::total_cmp);
            all
        };
        let (early, home) = (at(Q::ratio::<7, 2>()), at(Q::bars(4)));
        assert!((early[0] - home[0]).abs() <= 6.0, "{early:?} into {home:?}");
        early.iter().map(|p| p - early[0]).collect()
    };
    assert_eq!(of("5"), [0.0, 7.0, 12.0]);
    assert!(!of("2").contains(&7.0) && !of("2").contains(&6.0));
}

/// A way is to the ear what it begins with, and a stop as long as it is: void and
/// iron, that have few players, go no way twice in a song.
#[test]
fn no_way_is_gone_twice() {
    let first = |way: &String| -> String {
        let words: Vec<_> = way.split([' ', ')']).collect();
        let long = if words[0] == "(stop-short" { 2 } else { 1 };
        words[..long.min(words.len())].join(" ")
    };
    for (genre, style) in [("thall", "void"), ("living", "iron")] {
        let mut twice = Vec::new();
        for (n, text) in pages(genre, style, 40) {
            let mut all: Vec<_> = ways(&text).iter().map(first).collect();
            all.retain(|w| !w.is_empty());
            let many = all.len();
            all.sort();
            let again: Vec<_> = (all.windows(2).filter(|w| w[0] == w[1]))
                .map(|w| w[0].clone())
                .collect();
            if !again.is_empty() {
                twice.push(format!("{n}: of {many} {again:?}"));
            }
        }
        assert!(twice.is_empty(), "{style}: {}", twice.join("\n"));
    }
}

/// Every way a whole band can be stopped, and for how many bars before the line.
const WHOLE_STOPS: [(&str, f64); 6] = [
    ("(stop-short 1/2)", 0.125),
    ("(stop-short 1)", 0.25),
    ("(stop-short 2)", 0.5),
    ("(stop-short 4)", 1.0),
    // (Left to one who does not play there.)
    ("(stop-short 1 held)", 0.25),
    ("(leaves-early 2 drums bass lead)", 0.5),
];

/// Whoever strikes or still sounds in these bars before the calm that ends it.
fn plays_on(way: &str, bars: f64, books: fn(&str) -> Option<String>) -> Result<usize, String> {
    let seam = format!("(seam drop calm {way})");
    let text = page("", if way.is_empty() { "" } else { &seam });
    let s = super::super::as_written("page", &text, books).map_err(|e| e.to_string())?;
    let (from, line) = (12.0 - bars + 1e-6, 12.0 - 1e-6);
    // (A hush is everyone's, for as long as it lasts.)
    let hushed = |e: &Event| {
        let at = e.at.to_f64();
        e.what == What::Hush && at <= from && at + e.len.to_f64() >= line
    };
    if s.music.events.iter().any(hushed) {
        return Ok(0);
    }
    let there = |e: &&Event| {
        let at = e.at.to_f64();
        match e.what {
            What::Note { .. } => at < line && at + e.len.to_f64() > from,
            What::Hit { .. } => (from - 2e-6..line).contains(&at),
            _ => false,
        }
    };
    Ok(s.music.events.iter().filter(there).count())
}

#[test]
fn a_whole_band_can_be_stopped() {
    // The line that once tripped over a stop which names nobody.
    fn tripping(book: &str) -> Option<String> {
        let is = "(only-left ,beats ,@left)";
        let was = "(only-left ,beats ,@(if (is (nth left 1) 'nobody) '(l) left))";
        let text = shelf(book)?;
        assert!(book != "seams" || text.contains(is));
        Some(text.replace(is, was))
    }
    for (way, bars) in WHOLE_STOPS {
        assert_eq!(plays_on(way, bars, shelf), Ok(0), "{way}");
        assert_ne!(plays_on("", bars, shelf), Ok(0), "{way}");
        // Planted.
        let names_nobody = way.starts_with("(stop-short") && way.split(' ').count() == 2;
        assert_eq!(
            plays_on(way, bars, tripping).is_err(),
            names_nobody,
            "{way}"
        );
    }
}

/// Every style that writes a seam has its songs played, and its stops with them,
/// by the laws under `joined!`.
#[test]
fn whoever_writes_seams_is_played() {
    let mut writes = std::collections::BTreeSet::new();
    for genre in crate::vau::GENRES {
        for n in 98_000..98_040 {
            let text = crate::vau::page(genre, n).unwrap();
            let style = text.split_once("(style ").and_then(|t| t.1.split_once(')'));
            if text.contains("(seam ") {
                writes.insert((genre.to_owned(), style.unwrap_or_default().0.to_owned()));
            }
        }
    }
    let missed = |played: &[(&str, &str)]| -> Vec<String> {
        (writes.iter())
            .filter(|w| !played.contains(&(w.0.as_str(), w.1.as_str())))
            .map(|w| format!("{} {}", w.0, w.1))
            .collect()
    };
    assert_eq!(missed(JOINED), Vec::<String>::new());
    // Planted: one left out.
    for one in JOINED {
        let less: Vec<_> = JOINED.iter().filter(|j| *j != one).copied().collect();
        assert_eq!(missed(&less).len(), 1, "{one:?}");
    }
}

/// The edits of a song that are heard but for its seams: one stands on the only
/// bar where it is.
fn a_seam_covers_an_edit(p: &Piece) -> Option<String> {
    let unheard = |p: &Piece| -> std::collections::BTreeSet<String> {
        let all = super::growing::every_edit_is_heard(p).unwrap_or_default();
        // (By its bar and what it says: a page without seams has other lines.)
        let line = |w: &&str| !(w.starts_with('L') && w[1..].parse::<u32>().is_ok());
        (all.split("; ").filter(|f| f.contains("is not heard")))
            .map(|f| f.split(' ').filter(line).collect::<Vec<_>>().join(" "))
            .collect()
    };
    let with = unheard(p);
    if with.is_empty() {
        return None;
    }
    let plain = piece_of(p.genre, p.number, without(&p.page, None).0).unwrap();
    let anyway = unheard(&plain);
    let covered: Vec<_> = with.difference(&anyway).cloned().collect();
    (!covered.is_empty()).then(|| covered.join("; "))
}

/// Planted: a riff is changed in its last bar alone, and the seam after it has
/// that bar whole. A beat of it, and the change is heard.
#[test]
fn a_seam_that_covers_an_edit_is_caught() {
    let of = |way: &str| {
        let page = format!(
            "(use \"rewriting\") (use \"forms\") (use \"seams\")
(phrase first (seq (tune (1 4)) (tune (1 4)) (tune (1 4)) (tune (1 2) (3 2))))
(phrase riff first)
(phrase soft (section 4 quiet 0.5 (bass (loop riff))))
(phrase hard (section 4 full 0.9 (bass (loop riff)) (drums (loop (grid (kick \"X---X---X---X---\"))))))
(song t (bpm 120) (key d minor) (players (drums kit) (bass bassgtr))
  soft (rewrite riff (in-bar 4 (moved 2))) soft (rewrite riff (back-to first))
  (seam soft hard {way}) hard)"
        );
        a_seam_covers_an_edit(&piece_of("living", 0, page).unwrap())
    };
    assert_eq!(of("(already 1 drums)"), None);
    assert_eq!(of("(closing-in 1 bass)"), None);
    assert!(of("(closing-in 4 bass)").is_some());
}

macro_rules! joined {
    ($($name:ident: ($genre:literal, $style:literal)),* $(,)?) => {
        const JOINED: &[(&str, &str)] = &[$(($genre, $style)),*];

        $(mod $name {
            use super::*;

            #[test]
            fn its_seams_are_told_apart() {
                for (n, text) in pages($genre, $style, 40) {
                    let own = ways(&text);
                    assert_eq!(told_apart(&own), Ok(()), "{n}: {own:#?}");
                }
            }

            #[test]
            fn one_and_on() { played(0); }
            #[test]
            fn forty_and_on() { played(1); }
            #[test]
            fn eighty_and_on() { played(2); }
            #[test]
            fn six_score_and_on() { played(3); }
            #[test]
            fn eight_score_and_on() { played(4); }

            /// Two hundred songs are played, forty at a time, and none refused.
            fn played(nth: usize) {
                let refused: Vec<String> = (pages_from($genre, $style, 40 * nth, 40).iter())
                    .filter_map(|(n, text)| {
                        let song = song("page", text, shelf).map_err(|e| e.to_string());
                        let played = song.and_then(|s| play::score(&s).map_err(|e| e.0));
                        played.err().map(|e| format!("{n}: {e}"))
                    })
                    .collect();
                assert!(refused.is_empty(), "{refused:#?}");
            }

            #[test]
            fn its_seams_are_heard_where_they_stand() {
                let wrong: Vec<String> = (pages($genre, $style, 16).iter())
                    .filter_map(|(n, text)| Some(format!("{n}: {}", each_is_heard(text).err()?)))
                    .collect();
                assert!(wrong.is_empty(), "{}", wrong.join("\n"));
            }

            #[test]
            fn it_is_on_the_chords() {
                for (n, text) in pages($genre, $style, 40) {
                    assert_eq!(seams_are_on_the_chords(&text, shelf), Ok(()), "{n}\n{text}");
                }
            }

            #[test]
            fn covers_no_edit() { covered(0); }
            #[test]
            fn covers_no_edit_a_second() { covered(1); }
            #[test]
            fn covers_no_edit_a_third() { covered(2); }
            #[test]
            #[ignore = "minutes a style: for whoever changes a table"]
            fn covers_no_edit_a_fourth() { covered(3); }
            #[test]
            #[ignore = "minutes a style: for whoever changes a table"]
            fn covers_no_edit_a_fifth() { covered(4); }
            #[test]
            #[ignore = "minutes a style: for whoever changes a table"]
            fn covers_no_edit_a_sixth() { covered(5); }
            #[test]
            #[ignore = "minutes a style: for whoever changes a table"]
            fn covers_no_edit_a_seventh() { covered(6); }
            #[test]
            #[ignore = "minutes a style: for whoever changes a table"]
            fn covers_no_edit_an_eighth() { covered(7); }

            /// Seventy-two songs, nine at a time: the first three nines whenever the
            /// suite is run.
            fn covered(nth: usize) {
                let wrong: Vec<String> = (pages_from($genre, $style, 9 * nth, 9).into_iter())
                    .filter_map(|(n, text)| {
                        let p = piece_of($genre, n, text).unwrap();
                        Some(format!("{n}: {}", a_seam_covers_an_edit(&p)?))
                    })
                    .collect();
                assert!(wrong.is_empty(), "{}", wrong.join("\n"));
            }

            #[test]
            fn its_seams_leave_the_tune_whole() {
                for (n, text) in pages($genre, $style, 16) {
                    assert_eq!(tunes_are_whole(&text), Ok(()), "{n}\n{text}");
                }
            }
        })*
    };
}

joined! {
    iron: ("living", "iron"),
    night: ("living", "night"),
    razor: ("living", "razor"),
    weight: ("living", "weight"),
    tide: ("living", "tide"),
    hammer: ("living", "hammer"),
    engine: ("living", "engine"),
    stumble: ("living", "stumble"),
    atlanta: ("trap", "atlanta"),
    phonk: ("trap", "phonk"),
    pluggnb: ("trap", "pluggnb"),
    rage: ("trap", "rage"),
    ukdrill: ("trap", "ukdrill"),
    war: ("breakcore", "war"),
    gaze: ("breakcore", "gaze"),
    metal: ("breakcore", "metal"),
    dark: ("breakcore", "dark"),
    void: ("thall", "void"),
    brostep: ("dubstep", "brostep"),
    riddim: ("dubstep", "riddim"),
    tearout: ("dubstep", "tearout"),
    colorbass: ("dubstep", "colorbass"),
    deep: ("dubstep", "deep"),
    doom: ("thall", "doom"),
    deathcore: ("thall", "deathcore"),
    melodeath: ("thall", "melodeath"),
}

/// The stops of a page, `(stop-short 1 lead)`, as they are written.
fn stops(text: &str) -> impl Iterator<Item = &str> {
    let from = move |(at, _): (usize, &str)| &text[at..];
    let all = text.match_indices("(stop-short ").map(from);
    all.map(|t| &t[..=t.find(')').unwrap()])
}

/// A stop of these leaves somebody: their halls are too short to fill a hole.
#[test]
fn metal_and_melodeath_are_never_left_empty() {
    let empty = |text: &str| stops(text).any(|s| s.split_whitespace().count() < 3);
    for (genre, style) in [("breakcore", "metal"), ("thall", "melodeath")] {
        let mut planted = 0;
        for (n, text) in pages(genre, style, 60) {
            let all: Vec<_> = stops(&text).collect();
            assert!(!empty(&text), "{style} {n}: {all:?}");
            // (Planted: the lead was to go on, where nobody led.)
            if let Some(stop) = all.first() {
                assert!(
                    empty(&text.replacen(stop, "(stop-short 1)", 1)),
                    "{n}: {stop}"
                );
                planted += 1;
            }
        }
        assert!(planted > 30, "{style}: {planted}");
    }
}

/// "Same sort of switch ups": no two songs in forty go the same way from
/// beginning to end, and what comes before the last loud scene is one thing in
/// two songs of five at the most.
#[test]
fn songs_do_not_go_one_way() {
    for kind in ["iron", "night"] {
        let all: Vec<Vec<String>> = (pages("living", kind, 40).iter())
            .map(|p| ways(&p.1))
            .collect();
        assert_eq!(told_from_each_other(&all), Ok(()), "{kind}");
    }
}

#[test]
fn a_faulty_seam_is_caught() {
    let all = |w: &[&str]| w.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
    let four = all(&[
        "(stop-short 1)",
        "",
        "(upbeat 2 lead)",
        "(hinge 4 held)",
        "(lands 4 drums)",
    ]);
    assert_eq!(told_apart(&four), Ok(()));
    let songs = |k: usize| {
        let song = |n: usize| all(&[&n.to_string(), &(n % k).to_string(), "(hinge 4 lead)"]);
        (0..40).map(song).collect::<Vec<_>>()
    };
    assert_eq!(told_from_each_other(&songs(5)), Ok(()));
    assert!(told_from_each_other(&songs(2)).is_err());
    assert!(told_from_each_other(&[songs(5), songs(5)].concat()).is_err());
    for bad in [
        all(&["(stop-short 1)", "(stop-short 1)", "(upbeat 2 lead)"]),
        all(&["", "(stop-short 1)", "", "(upbeat 2 lead)", ""]),
        all(&["a", "b", "a", "b", "a"]),
    ] {
        assert!(told_apart(&bad).is_err(), "{bad:?}");
    }
    assert_eq!(
        each_is_heard(&page("(seam calm drop (already 1 drums))", "")),
        Ok(())
    );
    let nobody = each_is_heard(&page("(seam calm drop (hinge 4 lead))", ""));
    assert!(nobody.unwrap_err().contains("not heard"));
    let late = page("", "(seam drop calm (stop-short 1))");
    assert_eq!(
        tunes_are_whole(&page("", "(seam drop calm (stop-short 1 lead))")),
        Ok(())
    );
    assert!(tunes_are_whole(&late).is_err());
}
