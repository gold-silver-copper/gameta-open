//! What the desk does where one section becomes another: nothing that rings is
//! turned, in the hall or out of it, and a stop is a stop.

use super::*;
use crate::pattern::score::{Out, Part};
use crate::vau::play;

fn sung(page: &str) -> play::Song {
    song("t", page, shelf).unwrap_or_else(|e| panic!("{e}\n{page}"))
}

/// A quiet scene, a loud one, and the quiet one again.
fn page(before_the_loud: &str) -> String {
    format!(
        "(song t (bpm 120) (key d minor) (players (drums kit) (bass bassgtr) (lead viola) (held pad))
  (section 4 quiet 0.4 (held (loop (chords (1 1) (6 1)))) {before_the_loud})
  (section 8 full 0.9 (drums (loop (grid (kick \"X-------X-------\") (hats \"x-x-x-x-x-x-x-x-\"))))
    (bass (loop (tune (1 2) (5 2)))) (lead (loop (tune (5 1) (3 1) (4 2)))))
  (section 4 quiet 0.4 (held (loop (chords (1 1) (6 1))))))"
    )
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
    let s = sung(&page(""));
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

/// How long the hall rings at a bar.
fn hall(s: &play::Song, t: f64) -> f32 {
    let desk = play::score(s).unwrap().0.chart.desk;
    let line: Vec<(f64, f32)> = (desk.room_decay.points().iter())
        .map(|p| (p.0.to_f64(), p.1))
        .collect();
    at(&line, t)
}

/// A scene says how much the hall moves in it, and only it: a song that says nothing
/// of it has the hall as it always was.
#[test]
fn a_hall_stirs_as_a_scene_says() {
    let page = |line: &str| {
        format!(
            "(song t (bpm 120) (key d minor) (players (lead cello))
             (section 4 full (lead (hold 1))) (section 4 close {line} (lead (hold 1))) (section 4 open (lead (hold 1))))"
        )
    };
    let stirs = |line: &str| -> Vec<(f64, f32)> {
        let desk = play::score(&sung(&page(line))).unwrap().0.chart.desk;
        (desk.room_stir.points().iter())
            .map(|p| (p.0.to_f64(), p.1))
            .collect()
    };
    let own = stirs("(hall-stirs 0.15)");
    for (t, want) in [(0.5, 1.0), (3.5, 1.0), (4.5, 0.15), (7.5, 0.15), (8.5, 1.0)] {
        assert!((at(&own, t) - want).abs() < 1e-3, "bar {t}: {own:?}");
    }
    assert!(stirs("").is_empty() && stirs("(hall-stirs 1)").is_empty());
    let said = song("t", &page("(hall-stirs 2)"), shelf)
        .map(|_| ())
        .unwrap_err()
        .to_string();
    assert!(
        said.contains("hall-stirs goes from 0 to 1, not 2"),
        "{said}"
    );
}

#[test]
fn a_stop_is_a_stop_and_the_hall_dies_away_in_it() {
    let s = sung(&page("(breath 1)"));
    for (who, line) in faders(&s) {
        if who == "held" {
            assert!(at(&line, 3.9) < -80.0, "{who} {line:?}");
        }
        assert!(at(&line, 4.01) > -40.0, "{who} {line:?}");
    }
    // (A beat at 120 is half a second.)
    assert!(hall(&s, 3.9) < 0.5 && hall(&s, 3.7) > 1.0 && hall(&s, 5.0) > 1.0);
}

/// Two beats of nothing at all are a hole: the hall rings on in them, and dies away
/// before the blow; in one beat it is shut as well.
#[test]
fn a_long_stop_is_no_hole() {
    for (breath, shut) in [("(breath 1)", true), ("(breath 2)", false)] {
        let s = sung(&page(breath));
        let all = faders(&s);
        let held = &all.iter().find(|f| f.0 == "held").unwrap().1;
        assert_eq!(at(held, 3.9) < -80.0, shut, "{breath} {held:?}");
    }
    // What is left soon after a stop and at its end, and the blow (dB).
    let left = |breath: &str, soon: f64| {
        let score = play::score(&sung(&page(breath))).unwrap().0;
        let audio = crate::pattern::measure::render(&score, 0.0).unwrap();
        let of = |from: f64, to: f64| power(&audio, 120.0, (from, to));
        (of(soon, soon + 0.05), of(3.93, 3.98), of(4.0, 4.1))
    };
    let (long, short) = (left("(breath 2)", 3.55), left("(breath 1)", 3.8));
    println!("two beats {long:?}, one {short:?}");
    // It gets quieter, is still there, and is far under the blow. (Of four songs a
    // listener heard, it was 33 to 58 dB under it, and hung over in none.)
    assert!(long.1 < long.0 - 6.0 && long.1 > short.1 + 10.0);
    assert!(long.1 < long.2 - 30.0, "{long:?}");
}

#[test]
fn a_stop_soon_after_a_line_stops_too() {
    // (In a bar of three, a beat after its line, while the hall is still going
    // over from the scene before.)
    let s = sung(
        "(song t (bpm 240) (key c major) (meter 3/4) (players (lead cello))
  (section 1 full (lead (hold 1))) (section 1 quiet (lead (hold 2)) (breath 2))
  (section 1 full (lead (hold 3))) (section 1 full (lead (hold 3))))",
    );
    let own = &faders(&s)[0].1;
    assert!(at(own, 0.95) > -40.0 && at(own, 1.1) < -80.0, "{own:?}");
    assert!(hall(&s, 0.98) > 1.0 && hall(&s, 1.02) < 1.0);
}

#[test]
fn who_plays_in_one_rise_alone_rises_all_of_it() {
    let s = sung(
        "(song t (bpm 120) (key c major) (players (lead cello) (held pad))
  (section 8 quiet 0.4 (held (loop (chords (1 4))))) (section 4 rise 0.5 (lead (loop (tune (1 4)))))
  (section 4 full 0.9 (held (loop (chords (1 4))))))",
    );
    let all = faders(&s);
    let own = &all.iter().find(|f| f.0 == "lead").unwrap().1;
    // (Nothing moves before it; and it is the whole way there, not the end of one
    // that began with the song.)
    assert!((at(own, 0.0) - at(own, 8.0)).abs() < 0.01, "{own:?}");
    let (half, all_of_it) = (at(own, 10.0) - at(own, 8.0), at(own, 12.0) - at(own, 8.0));
    assert!(
        all_of_it > 1.0 && (all_of_it - 2.0 * half).abs() < 0.05,
        "{own:?}"
    );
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
