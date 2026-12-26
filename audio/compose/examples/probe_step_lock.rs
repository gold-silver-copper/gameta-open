//! 600-song (15 styles x 40 seeds 93040..93080) verification of `e1c582e4`:
//! 1. Kick+other machine drum cohesion (same kit + cross-player hats/clap):
//!    counts every pair written within <=3ms that ends >3ms apart (breaker's `lost 997`).
//! 2. Kick-vs-bass (>3ms) split into:
//!    - straight songs / even sixteenths (must be 0!)
//!    - swung odd sixteenths (all remaining >3ms pairs must be here!)
//! 3. Riddim +1/32 false pull check (must be 0!).
//! 4. Phonk uniform odd-sixteenth hat lean check (must be 0!).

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

fn swung_bars(sf: i64, swing: f64) -> f64 {
    let late = (2.0 * (swing - 50.0) / 100.0).clamp(0.0, 0.9);
    if late <= 0.0 || sf.rem_euclid(2) == 0 {
        sf as f64 / 16.0
    } else {
        (sf as f64 + late) / 16.0
    }
}

fn main() {
    let styles: &[(&str, Option<&str>)] = &[
        ("dubstep", Some("brostep")),
        ("dubstep", Some("colorbass")),
        ("dubstep", Some("deep")),
        ("dubstep", Some("riddim")),
        ("dubstep", Some("tearout")),
        ("breakcore", Some("neurofunk")),
        ("trap", Some("atlanta")),
        ("trap", Some("ukdrill")),
        ("trap", Some("pluggnb")),
        ("trap", Some("phonk")),
        ("trap", Some("rage")),
        ("witch house", Some("chapel")),
        ("witch house", Some("drag")),
        ("witch house", Some("hex")),
        ("witch house", Some("static")),
        ("living", None),
    ];

    println!(
        "style\tlost_drum_pairs\tlost_snare\tlost_hat\tbass_pairs\tstraight_or_even>3ms\tswung_odd>3ms\tpulled_late>5ms\that_limp"
    );
    let (
        mut g_lost,
        mut g_snare,
        mut g_hat,
        mut g_bp,
        mut g_bad_even,
        mut g_swung_odd,
        mut g_pull,
        mut g_limp,
    ) = (
        0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize,
    );

    for &(genre, style) in styles {
        let (
            mut lost,
            mut lost_snare,
            mut lost_hat,
            mut bp,
            mut bad_even,
            mut sw_odd,
            mut pull,
            mut limp,
        ) = (
            0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize,
        );

        for seed in 93040..93080u64 {
            let page = match style {
                Some(s) => vau::page_as(genre, s, seed).expect("page"),
                None => vau::piece(genre, seed).expect("piece").page,
            };
            let song = vau::song("p", &page, vau::shelf).expect("song");
            let (sc, _) = score(&song).expect("score");
            let ms_per_bar = 240_000.0 / f64::from(song.bpm);
            let hushed = hush_spans(&song.music);
            let machs: BTreeSet<&str> = song
                .players
                .iter()
                .filter(|p| {
                    p.tape.is_none()
                        && matches!(p.instrument, Instrument::Kit(_))
                        && !p.sits_at_a_kit()
                })
                .map(|p| &*p.name)
                .collect();
            if machs.is_empty() {
                continue;
            }
            let basses: BTreeSet<&str> = song
                .players
                .iter()
                .filter(|p| p.chair == Kind::Bass)
                .map(|p| &*p.name)
                .collect();

            let mut bass_grid: BTreeMap<i64, f64> = BTreeMap::new();
            for e in &song.music.events {
                if matches!(e.what, What::Note { .. })
                    && let Some(who) = e.part.as_deref()
                    && basses.contains(who)
                    && !hushed
                        .iter()
                        .any(|&(a, b)| e.at.to_f64() >= a && e.at.to_f64() < b)
                    && let Ok(st) = e.at.times(16)
                    && st.den() == 1
                {
                    bass_grid.insert(st.num(), e.at.to_f64());
                }
            }

            let mut w_kicks: BTreeMap<i64, f64> = BTreeMap::new();
            let mut w_others: Vec<(i64, Drum, f64)> = Vec::new();
            for e in &song.music.events {
                if let What::Hit { drum, .. } = e.what
                    && let Some(who) = e.part.as_deref()
                    && machs.contains(who)
                    && !hushed
                        .iter()
                        .any(|&(a, b)| e.at.to_f64() >= a && e.at.to_f64() < b)
                {
                    let w = e.at.to_f64();
                    let sf = (w * 16.0).floor() as i64;
                    if (w * 16.0 - sf as f64) >= 0.5 {
                        continue;
                    }
                    if drum == Drum::Kick {
                        w_kicks.entry(sf).and_modify(|x| *x = x.min(w)).or_insert(w);
                    } else {
                        w_others.push((sf, drum, w));
                    }
                }
            }

            let mut played: Vec<(Drum, f64)> = Vec::new();
            for (name, part) in sc.parts() {
                if machs.contains(*name)
                    && let Part::Voiced { voice, .. } = part
                    && let Some(kv) = voice.any().downcast_ref::<Voiced<Kit>>()
                {
                    for n in &kv.notes {
                        played.push((n.v.hit.drum, n.at.to_f64()));
                    }
                }
            }
            let p_kicks: Vec<f64> = played
                .iter()
                .filter(|(d, _)| *d == Drum::Kick)
                .map(|(_, t)| *t)
                .collect();

            // 1. Kick + other drum cohesion
            for (sf, drum, w_o) in &w_others {
                let Some(&w_k) = w_kicks.get(sf) else {
                    continue;
                };
                if (w_o - w_k).abs() * ms_per_bar > 3.0 {
                    continue;
                }
                let exp = swung_bars(*sf, song.swing);
                let pk = p_kicks
                    .iter()
                    .copied()
                    .min_by(|a, b| (a - exp).abs().total_cmp(&(b - exp).abs()));
                let po = played
                    .iter()
                    .filter(|(d, _)| {
                        *d == *drum
                            || (matches!(*drum, Drum::Hat | Drum::OpenHat)
                                && matches!(*d, Drum::Hat | Drum::OpenHat))
                    })
                    .map(|(_, t)| *t)
                    .min_by(|a, b| (a - exp).abs().total_cmp(&(b - exp).abs()));
                if let (Some(k), Some(o)) = (pk, po)
                    && (k - exp).abs() * ms_per_bar < 40.0
                    && (o - exp).abs() * ms_per_bar < 40.0
                    && (o - k).abs() * ms_per_bar > 3.0
                {
                    lost += 1;
                    if *drum == Drum::Snare {
                        lost_snare += 1;
                    } else if matches!(*drum, Drum::Hat | Drum::OpenHat) {
                        lost_hat += 1;
                    }
                }
            }

            // 2. Kick vs bass pairs
            for (&sf, &b_t) in &bass_grid {
                if !w_kicks.contains_key(&sf) {
                    continue;
                }
                if let Some(k_t) = p_kicks
                    .iter()
                    .copied()
                    .min_by(|a, b| (a - b_t).abs().total_cmp(&(b - b_t).abs()))
                {
                    bp += 1;
                    if (k_t - b_t).abs() * ms_per_bar > 3.0 {
                        if song.swing > 50.0 && sf.rem_euclid(2) == 1 {
                            sw_odd += 1;
                        } else {
                            bad_even += 1;
                        }
                    }
                }
            }

            // 3. Pulled late > 5 ms on non-swung steps
            for (&sf, &w_t) in &w_kicks {
                if song.swing > 50.0 && sf.rem_euclid(2) == 1 {
                    continue;
                }
                if let Some(k_t) = p_kicks
                    .iter()
                    .copied()
                    .min_by(|a, b| (a - w_t).abs().total_cmp(&(b - w_t).abs()))
                    && (k_t - w_t) * ms_per_bar > 5.0
                {
                    pull += 1;
                }
            }

            // 4. Uniform swung odd-16th hat lean (written odd primary hats vs swung(e.at))
            if song.swing > 50.0 {
                let late = (2.0 * (song.swing - 50.0) / 100.0).clamp(0.0, 0.9);
                let p_hats: Vec<f64> = played
                    .iter()
                    .filter(|(d, _)| matches!(*d, Drum::Hat | Drum::OpenHat))
                    .map(|(_, t)| *t)
                    .collect();
                for &(sf, drum, w_o) in &w_others {
                    if matches!(drum, Drum::Hat | Drum::OpenHat) && sf.rem_euclid(2) == 1 {
                        let frac = w_o * 16.0 - sf as f64;
                        let exp = (sf as f64 + late + frac * (1.0 - late)) / 16.0;
                        let best_ms = p_hats
                            .iter()
                            .map(|&t| (t - exp).abs() * ms_per_bar)
                            .fold(f64::INFINITY, f64::min);
                        if best_ms > 1.5 {
                            limp += 1;
                        }
                    }
                }
            }
        }
        g_lost += lost;
        g_snare += lost_snare;
        g_hat += lost_hat;
        g_bp += bp;
        g_bad_even += bad_even;
        g_swung_odd += sw_odd;
        g_pull += pull;
        g_limp += limp;
        let label = match style {
            Some(s) => format!("{genre}/{s}"),
            None => genre.to_string(),
        };
        println!(
            "{label:22}\t{lost:4}\t{lost_snare:4}\t{lost_hat:4}\t{bp:5}\t{bad_even:4}\t{sw_odd:4}\t{pull:4}\t{limp:4}"
        );
    }
    println!(
        "TOTAL                 \t{g_lost:4}\t{g_snare:4}\t{g_hat:4}\t{g_bp:5}\t{g_bad_even:4}\t{g_swung_odd:4}\t{g_pull:4}\t{g_limp:4}"
    );
}
