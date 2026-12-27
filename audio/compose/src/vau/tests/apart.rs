//! What the kinds of a genre are told apart by: what is played, and no name.

use crate::pattern::time::Q;
use crate::vau::music::What;
use crate::vau::{play, tape};
use std::collections::BTreeMap;
use synth::instruments::node::Drum;

/// A time as a whole number of small ticks, to be sorted and grouped by.
pub(super) fn tick(t: Q) -> i64 {
    (t.to_f64() * 3840.0).round() as i64
}

pub(super) fn strikes(drums: &[Drum], m: &crate::vau::music::Music) -> Vec<usize> {
    let text = tape::struck(drums, m).unwrap_or_default().replace('|', "");
    (text.chars().enumerate())
        .filter(|(_, c)| *c != '-')
        .map(|(i, _)| i)
        .collect()
}

/// The notes of each player: (start, length, pitch).
pub(super) fn parts(s: &play::Song) -> BTreeMap<String, Vec<(Q, Q, f32)>> {
    let mut parts: BTreeMap<String, Vec<(Q, Q, f32)>> = BTreeMap::new();
    for e in &s.music.events {
        if let What::Note { pitch, .. } = e.what {
            let who = e.part.as_deref().unwrap_or("").to_owned();
            parts.entry(who).or_default().push((e.at, e.len, pitch));
        }
    }
    for v in parts.values_mut() {
        v.sort_by(|a, b| (tick(a.0), a.2).partial_cmp(&(tick(b.0), b.2)).unwrap());
    }
    parts
}

/// Rhythm, harmony and form of a song: no player's name, no instrument,
/// no tempo (section lengths only as shares, since bars follow the tempo).
pub(super) fn features(s: &play::Song) -> Vec<f64> {
    let m = &s.music;
    let bars = m.len.0.to_f64().max(1.0);
    let kick = strikes(&[Drum::Kick], m);
    let snare = strikes(&[Drum::Snare], m);
    let all = strikes(
        &[
            Drum::Kick,
            Drum::Snare,
            Drum::Ghost,
            Drum::Clap,
            Drum::Hat,
            Drum::OpenHat,
            Drum::Ride,
            Drum::Crash,
            Drum::China,
            Drum::HighTom,
            Drum::MidTom,
            Drum::FloorTom,
            Drum::Timpani,
        ],
        m,
    );
    let at = |i: &usize, k: usize| i % 16 == k;
    let on3 = snare.iter().filter(|i| at(i, 8)).count() as f64;
    let on24 = snare.iter().filter(|i| at(i, 4) || at(i, 12)).count() as f64;
    let odd = all.iter().filter(|i| *i % 2 == 1).count() as f64;
    let mut out = vec![
        kick.len() as f64 / bars,
        snare.len() as f64 / bars,
        all.len() as f64 / bars,
        on3 / (on3 + on24 + 1.0),
        odd / (all.len() as f64 + 1.0),
    ];
    let parts = parts(s);
    let notes: Vec<(Q, Q, f32)> = parts.values().flatten().copied().collect();
    let n = notes.len().max(1) as f64;
    out.push(notes.len() as f64 / bars);
    let mut lens: Vec<f64> = notes.iter().map(|x| x.1.to_f64()).collect();
    lens.sort_by(f64::total_cmp);
    out.push(lens.get(lens.len() / 2).copied().unwrap_or(0.0));
    let mut classes = [0.0; 12];
    for x in &notes {
        let pc = (x.2.round() as i64 - i64::from(s.key)).rem_euclid(12);
        classes[pc as usize] += 1.0 / n;
    }
    out.extend(classes);
    out.push(notes.iter().filter(|x| x.2 < 48.0).count() as f64 / n);
    let mut at_once: BTreeMap<i64, Vec<f32>> = BTreeMap::new();
    for x in &notes {
        at_once.entry(tick(x.0)).or_default().push(x.2);
    }
    let chords: Vec<&Vec<f32>> = at_once.values().filter(|p| p.len() > 1).collect();
    let thirds = chords.iter().filter(|p| {
        p.iter().any(|a| {
            p.iter().any(|b| {
                let ic = ((a - b).abs().round() as i64) % 12;
                matches!(ic, 3 | 4 | 8 | 9)
            })
        })
    });
    out.push(thirds.count() as f64 / (chords.len() as f64 + 1.0));
    let mean =
        |v: &Vec<(Q, Q, f32)>| v.iter().map(|x| f64::from(x.2)).sum::<f64>() / v.len() as f64;
    let top = (parts.values().filter(|v| v.len() >= 16)).max_by(|a, b| mean(a).total_cmp(&mean(b)));
    let (steps, leaps) = top.map_or((0.0, 0.0), |v| {
        let d: Vec<f32> = v.windows(2).map(|w| (w[1].2 - w[0].2).abs()).collect();
        let k = d.len().max(1) as f64;
        (
            d.iter().filter(|x| **x <= 2.0).count() as f64 / k,
            d.iter().filter(|x| **x > 7.0).count() as f64 / k,
        )
    });
    out.push(steps);
    out.push(leaps);
    let sections = sections_of(s);
    let share = |r: &str| {
        sections
            .iter()
            .filter(|x| x.0 == r)
            .map(|x| x.2 - x.1)
            .sum::<f64>()
            / bars
    };
    let mut roles: Vec<&str> = sections.iter().map(|x| &*x.0).collect();
    roles.sort_unstable();
    roles.dedup();
    let first_full = (sections.iter())
        .position(|x| x.0 == "full")
        .map_or(1.0, |k| k as f64 / sections.len().max(1) as f64);
    out.extend([
        sections.len() as f64,
        share("full"),
        share("still") + share("quiet"),
        roles.len() as f64,
        first_full,
        s.meter.to_f64(),
    ]);
    out
}

/// Each section: its role, from and to (bars).
pub(super) fn sections_of(s: &play::Song) -> Vec<(String, f64, f64)> {
    (s.music.events.iter())
        .filter_map(|e| match &e.what {
            What::Section { role, .. } => Some((
                role.to_string(),
                e.at.to_f64(),
                e.at.to_f64() + e.len.to_f64(),
            )),
            _ => None,
        })
        .collect()
}

/// Leave-one-out, three nearest, z-scored: the share told right, and of each.
pub(super) fn told_apart(rows: &[(usize, Vec<f64>)]) -> (f64, Vec<f64>) {
    let dims = rows.first().map_or(0, |r| r.1.len());
    let n = rows.len() as f64;
    let mut z: Vec<Vec<f64>> = rows.iter().map(|r| r.1.clone()).collect();
    for d in 0..dims {
        let mean = rows.iter().map(|r| r.1[d]).sum::<f64>() / n;
        let sd = (rows.iter().map(|r| (r.1[d] - mean).powi(2)).sum::<f64>() / n).sqrt();
        for row in &mut z {
            row[d] = if sd > 1e-9 { (row[d] - mean) / sd } else { 0.0 };
        }
    }
    let kinds = rows.iter().map(|r| r.0).max().map_or(0, |m| m + 1);
    let (mut right, mut per, mut of) = (0usize, vec![0.0f64; kinds], vec![0.0f64; kinds]);
    for (i, (label, _)) in rows.iter().enumerate() {
        let mut near: Vec<(f64, usize)> = (rows.iter().enumerate())
            .filter(|(j, _)| *j != i)
            .map(|(j, r)| {
                let d: f64 = (z[i].iter().zip(&z[j])).map(|(a, b)| (a - b).powi(2)).sum();
                (d, r.0)
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut votes = vec![0usize; kinds];
        for x in near.iter().take(3) {
            votes[x.1] += 1;
        }
        let best = *votes.iter().max().unwrap();
        let guess = near.iter().take(3).find(|x| votes[x.1] == best).unwrap().1;
        of[*label] += 1.0;
        if guess == *label {
            right += 1;
            per[*label] += 1.0;
        }
    }
    let recall = per
        .iter()
        .zip(&of)
        .map(|(r, o)| r / o.max(1.0_f64))
        .collect();
    (right as f64 / n, recall)
}

pub(super) fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}
