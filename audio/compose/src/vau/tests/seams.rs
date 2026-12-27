//! The seams between two scenes: what a page writes there, and what the desk
//! does there of its own.

use super::*;
use crate::pattern::score::{Out, Part};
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
    song("t", page, shelf).unwrap_or_else(|e| panic!("{e}\n{page}"))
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
(phrase thrown (dice))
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
    let inside = "(phrase peek (par (rewrite theme (moved 1)))) (phrase odd (let ghost (dice)))";
    ev.text("t", inside, &here).unwrap();
    let nodes = read(
        "t",
        "(let ghost (dice)) (op crooked (x) here (let y x)) missing",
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
        "(song t (bpm 120) (key c major) (meter 3/4) (players (lead cello))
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

/// A riff that comes home on its scene's way is not home yet when the scene is
/// looked at: early, it stands on the chord there by its own lowest note. (A void
/// had its guitars a whole step beside it.)
#[test]
fn a_riff_not_home_yet_is_on_the_chord_when_it_is_early() {
    // (The scene ends over its fifth step, a; the bass is on the first, d.)
    let text = page("(seam calm drop (already 2 bass))", "").replace(
        "(bass (loop low-line))",
        "(bass (loop (free (low (low (tune (1 2) (1 2)))))))",
    );
    assert!(text.contains("(tune (1 2) (1 2))"));
    let s = sung(&text);
    let early: Vec<i32> = (s.music.events.iter())
        .filter(|e| e.part.as_deref() == Some("bass") && e.at < Q::bars(4))
        .filter_map(|e| match e.what {
            What::Note { pitch, .. } => Some((pitch.round() as i32).rem_euclid(12)),
            _ => None,
        })
        .collect();
    assert_eq!(early, [9]);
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

/// The faders of a song's players: who, and where each moves.
fn faders(s: &play::Song) -> Vec<(String, Vec<(f64, f32)>)> {
    let score = play::score(s).unwrap().0;
    let of = |(name, part): &(&'static str, Part)| {
        let out = match part {
            Part::Voiced { out, .. } | Part::Tape { out, .. } => out,
            Part::Pads(p) => &p.out,
            Part::Wobble(w) => &w.out,
            Part::Guitars(g) => &g.out,
            Part::Kit(_) => return None,
        };
        let Out::Strip(strip) = out else {
            return None;
        };
        let line = strip.fader.points().iter();
        Some((
            (*name).to_owned(),
            line.map(|(t, v)| (t.to_f64(), *v)).collect(),
        ))
    };
    score.parts().iter().filter_map(of).collect()
}

fn at(line: &[(f64, f32)], t: f64) -> f32 {
    let k = line.partition_point(|p| p.0 <= t);
    match (k.checked_sub(1).and_then(|k| line.get(k)), line.get(k)) {
        (Some(a), Some(b)) => a.1 + (b.1 - a.1) * ((t - a.0) / (b.0 - a.0)) as f32,
        (Some(a), None) | (None, Some(a)) => a.1,
        (None, None) => 0.0,
    }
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
    let own = |n: u64| {
        if genre != "living" {
            return Some((n, page_as(genre, style, n).unwrap()));
        }
        let text = super::super::page(genre, n).unwrap();
        (text.contains(&format!("(style {style})"))).then_some((n, text))
    };
    (97_000..).filter_map(own).take(many).collect()
}

/// The lines of a page's song.
fn lines(text: &str) -> Vec<String> {
    let trees = read::read("page", text).unwrap();
    let song = trees.iter().find(|t| t.head() == Some("song")).unwrap();
    let own = song.list().unwrap().iter().skip(2);
    own.map(ToString::to_string).collect()
}

/// Its seams, each by its ways alone, and the empty text where two scenes have
/// none between them.
fn ways(text: &str) -> Vec<String> {
    let (mut out, mut seam, mut scenes) = (Vec::new(), String::new(), 0);
    for l in lines(text) {
        if l.starts_with("(seam ") {
            seam = l.splitn(4, ' ').nth(3).unwrap_or_default().to_owned();
        } else if !l.starts_with('(') {
            if scenes > 0 {
                out.push(std::mem::take(&mut seam));
            }
            scenes += 1;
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
    let lines = edges(&s);
    let mut wrong = Vec::new();
    for k in 0.. {
        let (other, Some(said)) = without(text, Some(k)) else {
            break;
        };
        let mut others = vec![(other, said.clone())];
        let inner = &said[1..said.len() - 1];
        let ways = lists(inner);
        if ways.len() > 1 {
            // (And each of its ways by itself: the seam as it is, but for that.)
            let seams: Vec<&str> = lists(text)
                .into_iter()
                .find(|l| l.starts_with("(song "))
                .map(|song| lists(&song[1..song.len() - 1]))
                .unwrap_or_default();
            let mut seams = seams.into_iter().filter(|l| l.starts_with("(seam "));
            let whole = seams.nth(k).unwrap_or_default();
            for way in lists(&whole[1..whole.len() - 1]) {
                let less = whole.replacen(way, "", 1);
                others.push((text.replacen(whole, &less, 1), format!("{way} in {said}")));
            }
        }
        for (other, said) in others {
            let plain = written(&other).map_err(|e| e.to_string())?;
            let Some((a, b)) = apart(&plain, &s) else {
                wrong.push(format!("{said} is not heard"));
                continue;
            };
            let near =
                |t: &&f64| a >= **t - 2.1 && a <= **t + 0.05 && b >= **t - 1.1 && b <= **t + 2.1;
            if !lines.iter().any(|t| near(&t)) {
                wrong.push(format!("{said} is heard from {a} to {b}"));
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

/// Who comes to a line before it, hands or low end, is on the chords that are
/// there still: each of their notes is as far from the root of its chord as one
/// they play in the scene is from its own (a third may be the other third).
fn early_ones_are_on_the_chords(
    text: &str,
    books: fn(&str) -> Option<String>,
) -> Result<(), String> {
    let of = |text: &str| super::super::as_written("page", text, books).map_err(|e| e.to_string());
    let (s, plain) = (of(text)?, of(&without(text, None).0)?);
    let chords: Vec<(f64, i32)> = (s.music.events.iter())
        .filter_map(|e| match e.what {
            What::Stands(c) => Some((e.at.to_f64(), c.root)),
            _ => None,
        })
        .collect();
    let notes = |s: &play::Song| -> Vec<(String, f64, i32)> {
        (s.music.events.iter())
            .filter_map(|e| match (&e.what, e.part.as_deref()) {
                (What::Note { pitch, .. }, Some(who)) if !SINGERS.contains(&who) => {
                    let at = e.at.to_f64();
                    let on = chords.iter().rev().find(|c| c.0 <= at + 1e-6)?.1;
                    Some((
                        who.to_owned(),
                        at,
                        (pitch.round() as i32 - on).rem_euclid(12),
                    ))
                }
                _ => None,
            })
            .collect()
    };
    let (have, had) = (notes(&s), notes(&plain));
    let lines = edges(&s);
    for (k, line) in lines.iter().enumerate().skip(1) {
        // (Only who comes so: a chord that leans is meant to be another.)
        let Some(seam) = seam_before(text, k) else {
            continue;
        };
        let ways = ["(already ", "(goes-ahead ", "(closing-in ", "(swells "];
        let named: Vec<&str> = (lists(&seam[1..seam.len() - 1]).into_iter())
            .filter(|w| ways.iter().any(|x| w.starts_with(x)))
            .flat_map(|w| w.trim_end_matches(')').split_whitespace().skip(2))
            .collect();
        let end = lines.get(k + 1).copied().unwrap_or(f64::MAX);
        for who in named {
            let own: std::collections::BTreeSet<i32> = (have.iter())
                .filter(|n| n.0 == who && n.1 >= line - 1e-6 && n.1 < end)
                .map(|n| n.2)
                .collect();
            let early = (have.iter())
                .filter(|n| n.0 == who && n.1 < line - 1e-6 && n.1 >= line - 1.01)
                .filter(|n| !had.contains(n));
            for n in early {
                let near = |d: &i32| matches!((d - n.2).rem_euclid(12), 0 | 1 | 11);
                if !own.iter().any(near) {
                    let there =
                        |n: &&(String, f64, i32)| n.0 == who && (end - 1.0..end).contains(&n.1);
                    let last: Vec<_> = have.iter().filter(there).map(|n| (n.1, n.2)).collect();
                    return Err(format!(
                        "{who} at {} is {} over the root; {seam}; in the scene {own:?}, in its last bar {last:?}",
                        n.1, n.2
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Who is held over a line, or strikes once more over it, or goes on, hands or
/// low end, is on the chords that are there by then: a note is in the chord it
/// sounds under, all the while; or, struck there, as far from its root as one
/// they played before the line was from its own.
fn late_ones_are_on_the_chords(
    text: &str,
    books: fn(&str) -> Option<String>,
) -> Result<(), String> {
    let of = |text: &str| super::super::as_written("page", text, books).map_err(|e| e.to_string());
    let (s, plain) = (of(text)?, of(&without(text, None).0)?);
    let chords: Vec<_> = (s.music.events.iter())
        .filter_map(|e| match e.what {
            What::Stands(c) => Some((e.at.to_f64(), c)),
            _ => None,
        })
        .collect();
    let notes = |s: &play::Song| -> Vec<(String, f64, f64, f32)> {
        (s.music.events.iter())
            .filter_map(|e| match (&e.what, e.part.as_deref()) {
                (What::Note { pitch, .. }, Some(who)) if !SINGERS.contains(&who) => {
                    let at = e.at.to_f64();
                    Some((who.to_owned(), at, at + e.len.to_f64(), *pitch))
                }
                _ => None,
            })
            .collect()
    };
    let (have, had) = (notes(&s), notes(&plain));
    let lines = edges(&s);
    let from_root = |at: f64, pitch: f32| -> Option<i32> {
        let on = chords.iter().rev().find(|c| c.0 <= at + 1e-6)?.1;
        Some((pitch.round() as i32 - on.root).rem_euclid(12))
    };
    for (k, line) in lines.iter().enumerate().skip(1) {
        let Some(seam) = seam_before(text, k) else {
            continue;
        };
        let before = lines[k - 1];
        let ways = ["(hinge ", "(runs-down ", "(lands ", "(stays-on "];
        for way in lists(&seam[1..seam.len() - 1]) {
            if !ways.iter().any(|x| way.starts_with(x)) {
                continue;
            }
            let mut said = way.trim_end_matches(')').split_whitespace().skip(1);
            let beats: f64 = said.next().unwrap().parse().unwrap();
            for who in said {
                // (The low end with the tune in it sings.)
                if text.contains(&format!("({who} (loop (low (low (free theme)")) {
                    continue;
                }
                let theirs = |all: &[(String, f64, f64, f32)]| -> Vec<(f64, f64, f32)> {
                    let own = all.iter().filter(|n| n.0 == who);
                    own.map(|n| (n.1, n.2, n.3)).collect()
                };
                let old: std::collections::BTreeSet<i32> = (theirs(&had).iter())
                    .filter(|n| n.0 >= before - 1e-6 && n.0 < line - 1e-6)
                    .filter_map(|n| from_root(n.0, n.2))
                    .collect();
                let as_before = theirs(&had);
                for n in theirs(&have) {
                    let (from, to) = (n.0.max(*line), n.1);
                    let here = to > line + 0.03 && n.0 < line + beats / 4.0 - 1e-6;
                    if !here || n.0 < before || as_before.contains(&n) {
                        continue;
                    }
                    let mut under: Vec<_> = (chords.iter())
                        .filter(|c| c.0 > from + 1e-6 && c.0 < to - 0.03)
                        .map(|c| c.1)
                        .collect();
                    under.extend(
                        (chords.iter().rev())
                            .find(|c| c.0 <= from + 1e-6)
                            .map(|c| c.1),
                    );
                    let near =
                        |d: i32| (old.iter()).any(|o| matches!((o - d).rem_euclid(12), 0 | 1 | 11));
                    let struck = n.0 >= line - 1e-6 && from_root(n.0, n.2).is_some_and(near);
                    if !struck && !under.iter().all(|c| c.has(n.2)) {
                        return Err(format!("{who} plays {n:?} over {under:?}; {seam}"));
                    }
                }
            }
        }
    }
    Ok(())
}

/// Whoever sings what is to come, or was, on the other side of a line leans on the
/// chords there: no long note of it, on a strong beat, is beside them.
fn singers_lean_on_the_chords(text: &str, books: fn(&str) -> Option<String>) -> Result<(), String> {
    let of = |text: &str| super::super::as_written("page", text, books).map_err(|e| e.to_string());
    let (s, plain) = (of(text)?, of(&without(text, None).0)?);
    let sung = |s: &play::Song, leaning: bool| -> Vec<(String, Q, f32)> {
        let leans = |e: &&Event| {
            e.len >= Q::ratio::<1, 4>() && super::super::ground::Ground::leans(e.at, e)
        };
        (s.music.events.iter())
            .filter(|e| !leaning || leans(e))
            .filter_map(|e| match (&e.what, e.part.as_deref()) {
                (What::Note { pitch, .. }, Some(who)) if SINGERS.contains(&who) => {
                    Some((who.to_owned(), e.at, *pitch))
                }
                _ => None,
            })
            .collect()
    };
    let had = sung(&plain, false);
    for n in sung(&s, true) {
        let on = (s.music.events.iter())
            .filter_map(|e| match e.what {
                What::Stands(c) if e.at <= n.1 => Some((e.at, c)),
                _ => None,
            })
            .max_by_key(|c| c.0);
        // (What is only held longer is as it was struck.)
        let struck = had.iter().any(|h| h.0 == n.0 && h.1 == n.1 && h.2 == n.2);
        if !struck && on.is_some_and(|c| !c.1.has(n.2)) {
            return Err(format!(
                "{} sings {} at {} beside {on:?}",
                n.0,
                n.2,
                n.1.to_f64()
            ));
        }
    }
    Ok(())
}

/// Planted: a tune is heard before its line as if its chords were there. (An iron
/// song's second voice did, half a bar long: living 5.)
#[test]
fn who_sings_beside_the_chords_is_caught() {
    let as_it_is = |book: &str| Some(shelf(book)?.replace("(sung-over ", "(only-for "));
    // (The tune begins on the fifth step, and the last chord before is the second.)
    let of = |way: &str| {
        page(&format!("(seam calm drop {way})"), "").replace(
            "(phrase calm (section 4 quiet 0.4 (over way) (held (loop (low way)))))",
            "(phrase other (chords (5 1) (6 1) (4 1) (2 1)))
(phrase calm (section 4 quiet 0.4 (over other) (held (loop (low other)))))",
        )
    };
    assert!(of("").contains("(over other)"));
    for way in ["(calls 4 lead)", "(swells 4 lead)"] {
        assert_eq!(singers_lean_on_the_chords(&of(way), shelf), Ok(()), "{way}");
        assert!(
            singers_lean_on_the_chords(&of(way), as_it_is).is_err(),
            "{way}"
        );
    }
    let own = super::super::page("living", 5).unwrap();
    assert_eq!(singers_lean_on_the_chords(&own, shelf), Ok(()));
}

/// Planted: what is held is held whatever comes, and the old scene's blow is
/// struck as it was. (A growl held a bar's c# under the chord of f.)
#[test]
fn who_hangs_over_a_foreign_chord_is_caught() {
    let hangs = |book: &str| {
        let text = shelf(book)?.replace(
            "(taken-over ,scene ,@others)",
            "(free (only-for ,scene ,@others))",
        );
        Some(text.replace("'(follows ,w)", "'(several ,w)"))
    };
    // (The quiet scene has chords of its own.)
    let of = |way: &str| {
        page("", &format!("(seam drop calm {way})")).replace(
            "(phrase calm (section 4 quiet 0.4 (over way) (held (loop (low way)))))",
            "(phrase other (chords (2 1) (6 1) (4 1) (5 1)))
(phrase calm (section 4 quiet 0.4 (over other) (held (loop (low other)))))",
        )
    };
    assert!(of("").contains("(over other)"));
    for way in [
        "(hinge 4 bass)",
        "(lands 4 bass)",
        "(stays-on 4 bass)",
        "(hinge 8 bass)",
    ] {
        assert_eq!(
            late_ones_are_on_the_chords(&of(way), shelf),
            Ok(()),
            "{way}"
        );
    }
    for way in ["(hinge 4 bass)", "(lands 4 bass)"] {
        assert!(
            late_ones_are_on_the_chords(&of(way), hangs).is_err(),
            "{way}"
        );
    }
}

/// The seam before a song's `k`-th scene (the first is 0).
fn seam_before(text: &str, k: usize) -> Option<String> {
    let (mut seam, mut scenes) = (None, 0);
    for l in lines(text) {
        if l.starts_with("(seam ") {
            seam = Some(l);
        } else if !l.starts_with('(') || l.starts_with("(section ") {
            if scenes == k {
                return seam;
            }
            (seam, scenes) = (None, scenes + 1);
        }
    }
    None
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
                let refused: Vec<String> = (pages($genre, $style, 40 * (nth + 1)).iter())
                    .skip(40 * nth)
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
            fn who_comes_early_is_on_the_chords() {
                for (n, text) in pages($genre, $style, 40) {
                    assert_eq!(early_ones_are_on_the_chords(&text, shelf), Ok(()), "{n}\n{text}");
                }
            }

            #[test]
            fn who_goes_late_is_on_the_chords() {
                for (n, text) in pages($genre, $style, 40) {
                    assert_eq!(late_ones_are_on_the_chords(&text, shelf), Ok(()), "{n}\n{text}");
                    assert_eq!(singers_lean_on_the_chords(&text, shelf), Ok(()), "{n}\n{text}");
                }
            }

            #[test]
            fn covers_no_edit() { covered(0); }
            #[test]
            fn covers_no_edit_later() { covered(1); }
            #[test]
            fn covers_no_edit_at_last() { covered(2); }

            /// Seventy-two songs, twenty-four at a time.
            fn covered(nth: usize) {
                let wrong: Vec<String> = (pages($genre, $style, 24 * (nth + 1)).into_iter())
                    .skip(24 * nth)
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
    atlanta: ("trap", "atlanta"),
    void: ("thall", "void"),
}

/// Planted: whoever comes early copies the coming bar, in a chord that is not
/// there yet. (An 808 of trap did, a whole bar long: atlanta 58001.)
#[test]
fn who_copies_the_coming_bar_is_caught() {
    let copied = |book: &str| Some(shelf(book)?.replace("(taken-over ,scene", "(only-for ,scene"));
    let own = page_as("trap", "atlanta", 58_001).unwrap();
    assert_eq!(early_ones_are_on_the_chords(&own, shelf), Ok(()));
    let of = |way: &str| {
        page(&format!("(seam calm drop {way})"), "")
            .replace("(6 1) (4 1) (5 1)))", "(6 1) (4 1) (3 1)))")
    };
    for way in ["(closing-in 4 bass)", "(swells 4 bass)", "(already 2 bass)"] {
        let text = of(way);
        assert_eq!(early_ones_are_on_the_chords(&text, shelf), Ok(()), "{way}");
    }
    for way in ["(closing-in 4 bass)", "(swells 4 bass)"] {
        assert!(
            early_ones_are_on_the_chords(&of(way), copied).is_err(),
            "{way}"
        );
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
