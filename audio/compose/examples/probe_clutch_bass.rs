//! Score-only measurement for feral/drop-clutch (drop clutch + solo low-end
//! machine kick lock):
//! 1. 40 songs x (raw, melodeath, deathcore): dropped kicks (total, beat-1, songs).
//! 2. 40 songs x (5 trap + 3 witch house styles): kick-vs-808/bass pairs >3 ms apart
//!    and phonk odd-sixteenth swing preservation.

use compose::pattern::score::{Part, Voiced};
use compose::vau;
use compose::vau::music::{Music, What};
use compose::vau::play::{Instrument, score};
use std::collections::{BTreeMap, BTreeSet};
use synth::instruments::Kind;
use synth::instruments::node::{Drum, Kit};

fn hush_spans(m: &Music) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for e in m.events.iter().filter(|e| e.what == What::Hush) {
        if let Ok(end) = e.at.plus(e.len) {
            out.push((e.at.to_f64(), end.to_f64()));
        }
    }
    out
}

fn is_hushed(spans: &[(f64, f64)], t: f64) -> bool {
    spans.iter().any(|&(a, b)| t >= a && t < b)
}

fn main() {
    println!("=== 1. BLAST KICKS (40 songs/style, seeds 93040..93080) ===");
    for &(genre, style) in &[
        ("black metal", "raw"),
        ("thall", "melodeath"),
        ("thall", "deathcore"),
    ] {
        let (mut written_tot, mut played_tot, mut dropped_tot, mut beat1_drop, mut songs_drop) =
            (0usize, 0usize, 0usize, 0usize, 0usize);
        for seed in 93040..93080u64 {
            let page = vau::page_as(genre, style, seed).expect("page");
            let song = vau::song("p", &page, vau::shelf).expect("song");
            let (sc, _) = score(&song).expect("score");
            let bar_steps = (song.meter.to_f64() * 16.0).round() as i64;
            let hushed = hush_spans(&song.music);
            let kit_names: BTreeSet<&str> = song
                .players
                .iter()
                .filter(|p| p.sits_at_a_kit())
                .map(|p| &*p.name)
                .collect();
            let mut w_steps: Vec<i64> = Vec::new();
            for e in &song.music.events {
                if matches!(
                    e.what,
                    What::Hit {
                        drum: Drum::Kick,
                        ..
                    }
                ) && let Some(who) = e.part.as_deref()
                    && kit_names.contains(who)
                    && !is_hushed(&hushed, e.at.to_f64())
                {
                    w_steps.push((e.at.to_f64() * 16.0).floor() as i64);
                }
            }
            let mut p_steps: Vec<f64> = Vec::new();
            for (name, part) in sc.parts() {
                if kit_names.contains(*name)
                    && let Part::Voiced { voice, .. } = part
                    && let Some(kv) = voice.any().downcast_ref::<Voiced<Kit>>()
                {
                    for n in &kv.notes {
                        if n.v.hit.drum == Drum::Kick {
                            p_steps.push(n.at.to_f64() * 16.0);
                        }
                    }
                }
            }
            let mut used = vec![false; p_steps.len()];
            let mut s_drop = 0usize;
            for &ws in &w_steps {
                let mut best: Option<(usize, f64)> = None;
                for (i, &ps) in p_steps.iter().enumerate() {
                    if used[i] {
                        continue;
                    }
                    let d = (ps - ws as f64).abs();
                    if d < 0.48 && best.is_none_or(|(_, bd)| d < bd) {
                        best = Some((i, d));
                    }
                }
                if let Some((i, _)) = best {
                    used[i] = true;
                } else {
                    s_drop += 1;
                    if bar_steps > 0 && ws.rem_euclid(bar_steps) == 0 {
                        beat1_drop += 1;
                    }
                }
            }
            written_tot += w_steps.len();
            played_tot += p_steps.len();
            dropped_tot += s_drop;
            if s_drop > 0 {
                songs_drop += 1;
            }
        }
        println!(
            "{genre}/{style:10}: written={written_tot:5} played={played_tot:5} dropped={dropped_tot:4} beat1_dropped={beat1_drop:2} songs_with_drops={songs_drop}/40"
        );
    }

    println!("\n=== 2. KICK vs 808/BASS ALIGNMENT (40 songs/style, seeds 93040..93080) ===");
    for &(genre, style) in &[
        ("trap", "atlanta"),
        ("trap", "ukdrill"),
        ("trap", "pluggnb"),
        ("trap", "phonk"),
        ("trap", "rage"),
        ("witch house", "chapel"),
        ("witch house", "drag"),
        ("witch house", "hex"),
        ("witch house", "static"),
    ] {
        let (mut mach_songs, mut pairs, mut over3, mut swung_odd) =
            (0usize, 0usize, 0usize, 0usize);
        let mut deltas: Vec<f64> = Vec::new();
        for seed in 93040..93080u64 {
            let page = vau::page_as(genre, style, seed).expect("page");
            let song = vau::song("p", &page, vau::shelf).expect("song");
            let (sc, _) = score(&song).expect("score");
            let ms_per_bar = 240_000.0 / f64::from(song.bpm);
            let hushed = hush_spans(&song.music);
            let mach_names: BTreeSet<&str> = song
                .players
                .iter()
                .filter(|p| matches!(p.instrument, Instrument::Kit(_)) && !p.sits_at_a_kit())
                .map(|p| &*p.name)
                .collect();
            if mach_names.is_empty() {
                continue;
            }
            mach_songs += 1;
            let basses: BTreeSet<&str> = song
                .players
                .iter()
                .filter(|p| p.chair == Kind::Bass)
                .map(|p| &*p.name)
                .collect();
            let mut bass_at: BTreeMap<i64, f64> = BTreeMap::new();
            for e in &song.music.events {
                if matches!(e.what, What::Note { .. })
                    && let Some(who) = e.part.as_deref()
                    && basses.contains(who)
                    && !is_hushed(&hushed, e.at.to_f64())
                {
                    let sf = (e.at.to_f64() * 16.0).floor() as i64;
                    let t = e.at.to_f64();
                    bass_at.entry(sf).and_modify(|x| *x = x.min(t)).or_insert(t);
                }
            }
            let mut written_kicks: BTreeSet<i64> = BTreeSet::new();
            for e in &song.music.events {
                if matches!(
                    e.what,
                    What::Hit {
                        drum: Drum::Kick,
                        ..
                    }
                ) && let Some(who) = e.part.as_deref()
                    && mach_names.contains(who)
                    && !is_hushed(&hushed, e.at.to_f64())
                {
                    let sf = (e.at.to_f64() * 16.0).floor() as i64;
                    if (e.at.to_f64() * 16.0 - sf as f64) < 0.5 {
                        written_kicks.insert(sf);
                    }
                }
            }
            let mut played_kicks: Vec<f64> = Vec::new();
            for (name, part) in sc.parts() {
                if mach_names.contains(*name)
                    && let Part::Voiced { voice, .. } = part
                    && let Some(kv) = voice.any().downcast_ref::<Voiced<Kit>>()
                {
                    for n in &kv.notes {
                        if n.v.hit.drum == Drum::Kick {
                            played_kicks.push(n.at.to_f64());
                        } else {
                            let pos = n.at.to_f64() * 16.0;
                            let sf = pos.floor() as i64;
                            if sf.rem_euclid(2) == 1
                                && (pos - sf as f64) * (ms_per_bar / 16.0) > 10.0
                            {
                                swung_odd += 1;
                            }
                        }
                    }
                }
            }
            for (sf, b_t) in bass_at {
                if !written_kicks.contains(&sf) {
                    continue;
                }
                if let Some(k_t) = played_kicks
                    .iter()
                    .copied()
                    .min_by(|x, y| (x - b_t).abs().total_cmp(&(y - b_t).abs()))
                {
                    let d_ms = (k_t - b_t).abs() * ms_per_bar;
                    if d_ms < 60.0 {
                        pairs += 1;
                        deltas.push(d_ms);
                        if d_ms > 3.0 {
                            over3 += 1;
                        }
                    }
                }
            }
        }
        deltas.sort_by(f64::total_cmp);
        let med = deltas.get(deltas.len() / 2).copied().unwrap_or(0.0);
        let max = deltas.last().copied().unwrap_or(0.0);
        println!(
            "{genre:11}/{style:8}: mach_songs={mach_songs:2}/40 pairs={pairs:5} >3ms={over3:5} ({:5.1}%) med={med:5.2}ms max={max:5.2}ms swung_odd={swung_odd}",
            100.0 * over3 as f64 / pairs.max(1) as f64
        );
    }
}
