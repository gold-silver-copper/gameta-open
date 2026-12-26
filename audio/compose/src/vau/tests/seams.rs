//! The seams between two scenes: what a page writes there, and what the desk
//! does there of its own.

use super::*;
use crate::pattern::score::{Out, Part};
use crate::vau::music::Event;
use crate::vau::play;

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
  calm {first} drop {second} calm)"
    )
}

fn sung(page: &str) -> play::Song {
    song("t", page, shelf).unwrap_or_else(|e| panic!("{e}\n{page}"))
}

/// What sounds, or stops what sounds, as it is told apart by ear.
fn heard(s: &play::Song) -> Vec<(f64, f64, String, String)> {
    let of = |e: &Event| {
        let what = match &e.what {
            What::Section { .. } | What::Stands(_) | What::Grows | What::Lingers => return None,
            other => format!("{other:?}"),
        };
        let who = e.part.as_deref().unwrap_or("-").to_owned();
        Some((e.at.to_f64(), e.at.to_f64() + e.len.to_f64(), who, what))
    };
    let mut all: Vec<_> = s.music.events.iter().filter_map(of).collect();
    all.sort_by(|a, b| a.partial_cmp(b).unwrap());
    all
}

/// From when to when two songs differ.
fn apart(a: &play::Song, b: &play::Song) -> Option<(f64, f64)> {
    let (a, b) = (heard(a), heard(b));
    let only = a.iter().filter(|x| !b.contains(x));
    let other = b.iter().filter(|x| !a.contains(x));
    only.chain(other).fold(None, |m, x| {
        Some(m.map_or((x.0, x.1), |(p, q): (f64, f64)| (p.min(x.0), q.max(x.1))))
    })
}

#[test]
fn a_seam_that_adds_nothing_leaves_the_song_as_it_was() {
    let plain = sung(&page("", ""));
    // (It has looked at both scenes, one that rewrites its tune among them.)
    let looked =
        "(seam calm drop (hinge 2 lead) (already 2 held) (swells 2 held) (stays-on 2 lead))";
    let after = "(seam drop calm (upbeat 2 lead) (closing-in 4 lead) (hinge 2 held) (stays-on 4 held))";
    let s = sung(&page(looked, after));
    assert_eq!(apart(&plain, &s), None);
    assert_eq!(plain.versions, s.versions);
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
  calm {seam} drop (rewrite theme turned-round) drop calm)"
    )
}

#[test]
fn a_scene_that_is_only_looked_at_is_left_as_it_was() {
    let plain = sung(&restless(""));
    let looked = sung(&restless(
        "(seam calm drop (hinge 2 lead) (already 2 held) (closing-in 4 held))",
    ));
    assert_eq!(apart(&plain, &looked), None);
    assert_eq!(plain.versions, looked.versions);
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

#[test]
fn every_way_is_heard_at_the_line_and_nowhere_else() {
    let plain = sung(&page("", ""));
    // (The loud scene is bars 4 to 12.)
    for (way, from, to) in [
        ("(upbeat 2 lead)", 3.5, 4.0),
        ("(already 1 drums)", 3.75, 4.0),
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
    ] {
        let s = sung(&page("", &format!("(seam drop calm {way})")));
        let Some((a, b)) = apart(&plain, &s) else {
            panic!("{way}: nobody hears it");
        };
        assert!(a >= from - 0.02 && b <= to + 0.02, "{way}: {a} to {b}");
    }
}

#[test]
fn an_upbeat_comes_to_the_tune_by_its_own_notes() {
    let s = sung(&page("(seam calm drop (upbeat 2 lead))", ""));
    let sung: Vec<f32> = (s.music.events.iter())
        .filter(|e| e.part.as_deref() == Some("lead"))
        .filter(|e| (3.5..4.5).contains(&e.at.to_f64()))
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

#[test]
fn a_seam_is_a_phrase_and_can_be_rewritten() {
    let text = page("crossing (rewrite crossing (put-for 'drums 'bass))", "")
        .replace(
            "(phrase way",
            "(phrase crossing (seam calm drop (already 2 drums)))\n(phrase way",
        )
        .replace(" calm)", " calm crossing drop)");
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
    let text = page("", "").replace(" calm)", " calm (seam calm drop (stop-short 1)))");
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

/// Nobody who rings on over a line is touched there.
fn left_alone(all: &[(String, Vec<(f64, f32)>)], line: f64, who: &str) -> Result<(), String> {
    let own = all.iter().find(|f| f.0.starts_with(who));
    let (_, own) = own.ok_or_else(|| format!("no {who}"))?;
    let (before, after) = (at(own, line - 0.05), at(own, line + 0.5));
    if (before - after).abs() > 0.01 {
        return Err(format!(
            "{who} goes from {before} to {after} dB as they ring"
        ));
    }
    Ok(())
}

#[test]
fn whoever_does_not_play_on_rings_out_as_they_were() {
    let s = sung(&page("", ""));
    let all = faders(&s);
    // (The drums stop at bar 12, and their last cymbal does not.)
    assert_eq!(left_alone(&all, 12.0, "drums"), Ok(()));
    assert_eq!(left_alone(&all, 12.0, "bass"), Ok(()));
    // Who comes in there is as loud as the scene is, at once.
    let held = &all.iter().find(|f| f.0 == "held").unwrap().1;
    let lead = &all.iter().find(|f| f.0 == "lead").unwrap().1;
    assert!((at(held, 12.0) - at(held, 14.0)).abs() < 0.01);
    assert!((at(lead, 4.0) - at(lead, 6.0)).abs() < 0.01);
    // The hall is nobody's to turn: what comes back from it does.
    let desk = play::score(&s).unwrap().0.chart.desk;
    assert!(desk.room_return.is_empty() && desk.level.points().len() == 1);
    // Planted: the desk as it was, everyone turned down on the line.
    let cut: Vec<_> = (all.iter())
        .map(|(n, l)| {
            let was = at(l, 11.9);
            (
                n.clone(),
                vec![(0.0, was), (11.996, was), (12.0, was - 8.0)],
            )
        })
        .collect();
    assert!(left_alone(&cut, 12.0, "drums").is_err());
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

/// The power (dB) of a stereo render from one bar to another.
fn power(x: &[f32], bpm: f64, (from, to): (f64, f64)) -> f64 {
    let rate = crate::pattern::lower::RATE as f32;
    let at = |b: f64| (2 * crate::pattern::measure::frame(b, bpm, rate)).min(x.len());
    let own = &x[at(from)..at(to)];
    let sum: f64 = own.iter().map(|v| f64::from(*v).powi(2)).sum();
    10.0 * (sum / own.len().max(1) as f64 + 1e-12).log10()
}

#[test]
fn a_cymbal_rings_on_into_a_quiet_scene() {
    // Two bars and a crash on their last beat, and then nobody: in a scene as
    // loud, or in a still.
    let after = |scene: &str| {
        let text = format!(
            "(song t (bpm 120) (key d minor) (hall 2.4 1.2) (players (drums tight-kit) (held pad))
(section 2 full 0.9 (drums (grid (kick \"X-------X-------|X-------X-------\") (crash \"----------------|------------X---\"))))
(section 2 {scene} (held (rest 8))) (section 2 full 0.9 (drums (loop (grid (kick \"X-------\"))))))"
        );
        let score = play::score(&sung(&text)).unwrap().0;
        crate::pattern::measure::render(&score, 0.0).unwrap()
    };
    let (still, full) = (after("still 0.3"), after("full 0.9"));
    // (The three scenes are not leant alike before the line either: by so much.)
    let apart = |a: &[f32], span: (f64, f64)| power(a, 120.0, span) - power(&full, 120.0, span);
    let before = apart(&still, (1.75, 2.0));
    for span in [(2.0, 2.06), (2.06, 2.12), (2.12, 2.25)] {
        let now = apart(&still, span) - before;
        assert!(now.abs() < 1.5, "{now:.1} dB at {span:?}");
    }
    // Planted: the whole desk turned down on the line, as it was.
    let line = 2 * crate::pattern::measure::frame(2.0, 120.0, crate::pattern::lower::RATE as f32);
    let cut: Vec<f32> = (still.iter().enumerate())
        .map(|(i, v)| if i < line { *v } else { 0.35 * v })
        .collect();
    assert!((apart(&cut, (2.0, 2.06)) - before).abs() > 6.0);
}
