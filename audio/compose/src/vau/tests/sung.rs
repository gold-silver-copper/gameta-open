//! What a tune has that somebody could sing: one law, for every style's tunes.

use crate::pattern::time::Q;
use crate::pattern::tower::Scale;

/// A note: when, how long (bars) and how high.
pub type Note = (Q, Q, f32);

/// A pitch as a place on its key's scale, two to a step: what lies between
/// two steps has a place of its own.
fn place(pitch: f32, key: i32, mode: Scale) -> i32 {
    let steps = mode.steps();
    let up = pitch.round() as i32 - key;
    let within = up.rem_euclid(12);
    let k = steps.iter().rposition(|s| *s <= within).unwrap_or(0);
    let between = i32::from(steps[k] != within);
    2 * (up.div_euclid(12) * steps.len() as i32 + k as i32) + between
}

/// Whether four notes come again, in the same rhythm and as far from each
/// other: in steps of the scale, since who takes a phrase up a step lower
/// sings the same phrase, though its semitones are others.
pub fn said_twice(t: &[Note], key: i32, mode: Scale) -> bool {
    again(t, |a, b| place(b, key, mode) - place(a, key, mode))
}

/// The same by semitones: what the law asked before.
fn said_twice_exactly(t: &[Note]) -> bool {
    again(t, |a, b| (b - a).round() as i32)
}

fn again(t: &[Note], far: impl Fn(f32, f32) -> i32) -> bool {
    let cells: Vec<(Vec<i32>, Vec<Q>)> = (t.windows(4))
        .map(|w| {
            let moves = w.windows(2).map(|p| far(p[0].2, p[1].2)).collect();
            (moves, w.iter().map(|n| n.1).collect())
        })
        .collect();
    (cells.iter().enumerate()).any(|(i, c)| cells[i + 1..].contains(c))
}

/// Steps, few leaps, a held note, an idea said twice, one peak.
pub fn singable(t: &[Note], key: i32, mode: Scale) -> Result<(), String> {
    let d: Vec<f32> = t.windows(2).map(|w| w[1].2 - w[0].2).collect();
    let k = d.len().max(1) as f64;
    let steps = d.iter().filter(|x| x.abs() <= 2.0).count() as f64 / k;
    let leaps = d.iter().filter(|x| x.abs() > 7.0).count() as f64 / k;
    let peak = t.iter().map(|x| x.2).fold(f32::MIN, f32::max);
    let peaks = t.iter().filter(|x| (x.2 - peak).abs() < 0.01).count();
    let mut no = Vec::new();
    if steps < 0.5 {
        no.push(format!("steps {steps:.2}"));
    }
    if leaps > 0.1 {
        no.push(format!("leaps {leaps:.2}"));
    }
    if !t.iter().any(|x| x.1 >= Q::ratio::<1, 4>()) {
        no.push("nothing held".into());
    }
    if !said_twice(t, key, mode) {
        no.push("no idea said twice".into());
    }
    if peaks != 1 {
        no.push(format!("{peaks} peaks"));
    }
    if no.is_empty() {
        Ok(())
    } else {
        Err(no.join(", "))
    }
}

/// A tune of quarter notes on these steps of D minor.
fn quarters(steps: &[i32]) -> Vec<Note> {
    let scale = Scale::Aeolian.steps();
    (steps.iter().enumerate())
        .map(|(i, s)| {
            let up = 12 * s.div_euclid(7) + scale[s.rem_euclid(7) as usize];
            let at = Q::ratio::<1, 4>().times(i as i64).unwrap();
            (at, Q::ratio::<1, 4>(), (62 + up) as f32)
        })
        .collect()
}

#[test]
fn a_phrase_taken_up_a_step_lower_is_said_twice() {
    // (D E F A, then C D E G: a half tone where there is a whole one after.)
    let t = quarters(&[0, 1, 2, 4, -1, 0, 1, 3]);
    assert!(said_twice(&t, 2, Scale::Aeolian));
    assert!(!said_twice_exactly(&t));
    // Another phrase, or the same in another rhythm, is not.
    let other = quarters(&[0, 1, 2, 4, 3, 5, 0, -1]);
    assert!(!said_twice(&other, 2, Scale::Aeolian));
    let mut slower = t.clone();
    slower[5].1 = Q::ratio::<1, 2>();
    assert!(!said_twice(&slower, 2, Scale::Aeolian));
    // Nor is a long line that never comes again.
    let line = quarters(&[0, 1, 3, 2, 4, 6, 5, 3, 7, 4, 2, 1]);
    assert!(!said_twice(&line, 2, Scale::Aeolian));
}

/// Tunes of living songs, their notes shuffled: they have the same steps and
/// lengths, and no idea. The law must not find one in more than two of a
/// hundred.
#[test]
fn a_scrambled_tune_has_no_idea() {
    use super::super::music::What;
    use super::super::{as_written, books::shelf, page};
    let (mut tunes, mut by_steps, mut exactly) = (0, 0, 0);
    let (mut whole, mut before) = (0, 0);
    for n in 0..40 {
        let page = page("living", n).unwrap();
        let start = page.find("(song ").unwrap();
        let key = &page[start + page[start..].find("(key ").unwrap()..];
        let key = &key[..=key.find(')').unwrap()];
        let text = format!(
            "{}\n(song t (bpm 120) {key} (players (lead cello)) (section 16 full (lead (free motif))))",
            &page[..start]
        );
        let s = as_written("t", &text, shelf).unwrap_or_else(|f| panic!("{n}: {f}"));
        let t: Vec<Note> = (s.music.events.iter())
            .filter_map(|e| match e.what {
                What::Note { pitch, .. } => Some((e.at, e.len, pitch)),
                _ => None,
            })
            .collect();
        whole += usize::from(said_twice(&t, s.key, s.mode));
        before += usize::from(said_twice_exactly(&t));
        for k in 0..50u64 {
            let mut mixed = t.clone();
            for i in (1..mixed.len()).rev() {
                let j = seed::mix(seed::mix(n, k), i as u64) as usize % (i + 1);
                let (a, b) = (mixed[i], mixed[j]);
                (mixed[i].1, mixed[i].2) = (b.1, b.2);
                (mixed[j].1, mixed[j].2) = (a.1, a.2);
            }
            tunes += 1;
            by_steps += usize::from(said_twice(&mixed, s.key, s.mode));
            exactly += usize::from(said_twice_exactly(&mixed));
        }
    }
    println!("of 40 tunes {whole} say an idea twice ({before} by semitones)");
    println!("of {tunes} scrambled, {by_steps} ({exactly} by semitones)");
    panic!("(printed)");
    #[allow(unreachable_code)]
    assert!(50 * by_steps <= tunes, "{by_steps} of {tunes} scrambled");
}

#[test]
fn figures() {
    use super::super::music::What;
    use super::super::{GENRES, as_written, books::shelf, page, style};
    use std::collections::BTreeMap;
    let mut out = String::new();
    for genre in GENRES {
        let mut by: BTreeMap<String, [usize; 5]> = BTreeMap::new();
        for n in 94_000..94_200u64 {
            let kind = style(genre, n).unwrap_or_default();
            let row = by.entry(kind).or_default();
            if row[0] == 40 { continue; }
            let page = page(genre, n).unwrap();
            let Some(name) = ["motif", "theme", "hook", "voice", "line", "subject", "hymn"].into_iter()
                .find(|p| page.contains(&format!("(phrase {p} "))  || page.contains(&format!("(phrase {p}\n"))) else { continue };
            let start = page.find("(song ").unwrap();
            let key = &page[start + page[start..].find("(key ").unwrap()..];
            let key = &key[..=key.find(')').unwrap()];
            let text = format!("{}\n(song t (bpm 120) {key} (players (lead cello)) (section 16 full (lead {name})))", &page[..start]);
            let Ok(s) = as_written("t", &text, shelf) else { continue };
            let mut top: BTreeMap<Q, Note> = BTreeMap::new();
            for e in &s.music.events {
                if let What::Note { pitch, .. } = e.what {
                    let x = top.entry(e.at).or_insert((e.at, e.len, pitch));
                    if pitch > x.2 { *x = (e.at, e.len, pitch); }
                }
            }
            let t: Vec<Note> = top.into_values().collect();
            let law = singable(&t, s.key, s.mode);
            let rest = match &law { Ok(()) => true, Err(e) => e == "no idea said twice" };
            row[0] += 1;
            row[1] += usize::from(said_twice_exactly(&t));
            row[2] += usize::from(said_twice(&t, s.key, s.mode));
            row[3] += usize::from(rest && said_twice_exactly(&t));
            row[4] += usize::from(law.is_ok());
        }
        for (k, r) in by {
            out += &format!("SUNG {genre} {k}: of {} twice {} -> {}, whole law {} -> {}\n", r[0], r[1], r[2], r[3], r[4]);
        }
    }
    println!("{out}");
    panic!("(printed)");
}
