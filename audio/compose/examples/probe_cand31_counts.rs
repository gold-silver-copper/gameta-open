//! Single fast count for Candidate 31:
//! 1. Verify `fa726386` (exact-grid bass lock):
//!    - All 10 riddim +1/32 false matches (93053, 93059, 93062, 93065, 93074) stay at written .125
//!    - All trap (5 styles), witch house (4 styles), dubstep (5 styles) true kick+bass pairs stay 0 >3ms
//!    - Count whether ANY song writes both a machine kick and a Kind::Bass note on a 1/32 (frac >= 0.45)
//! 2. Count odd-sixteenth non-bass notes (melody/chords/colour, free vs non-free) and
//!    coincidences with odd-sixteenth bass/kick in phonk, atlanta, drag (40 songs each),
//!    and list best seeds for blind Today / A / B rendering.

use compose::pattern::score::{Part, Voiced};
use compose::vau;
use compose::vau::music::{Music, Pull, What};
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

fn main() {
    println!("=== 1. VERIFY fa726386: RIDDIM FALSE MATCHES + TRUE PAIRS + 1/32 CHECK ===");
    let styles: &[(&str, &str)] = &[
        ("dubstep", "brostep"),
        ("dubstep", "colorbass"),
        ("dubstep", "deep"),
        ("dubstep", "riddim"),
        ("dubstep", "tearout"),
        ("trap", "atlanta"),
        ("trap", "ukdrill"),
        ("trap", "pluggnb"),
        ("trap", "phonk"),
        ("trap", "rage"),
        ("witch house", "chapel"),
        ("witch house", "drag"),
        ("witch house", "hex"),
        ("witch house", "static"),
    ];
    let (mut tot_pairs, mut tot_over3, mut tot_pulled_late, mut both_32nd) =
        (0usize, 0usize, 0usize, 0usize);
    for &(genre, style) in styles {
        let (mut pairs, mut over3, mut pulled_late, mut s32) = (0usize, 0usize, 0usize, 0usize);
        for seed in 93040..93080u64 {
            let page = vau::page_as(genre, style, seed).expect("page");
            let song = vau::song("p", &page, vau::shelf).expect("song");
            let (sc, _) = score(&song).expect("score");
            let ms_per_bar = 240_000.0 / f64::from(song.bpm);
            let hushed = hush_spans(&song.music);
            let machs: BTreeSet<&str> = song
                .players
                .iter()
                .filter(|p| matches!(p.instrument, Instrument::Kit(_)) && !p.sits_at_a_kit())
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
            let mut bass_32: BTreeSet<i64> = BTreeSet::new();
            for e in &song.music.events {
                if matches!(e.what, What::Note { .. })
                    && let Some(who) = e.part.as_deref()
                    && basses.contains(who)
                    && !hushed
                        .iter()
                        .any(|&(a, b)| e.at.to_f64() >= a && e.at.to_f64() < b)
                {
                    if let Ok(st) = e.at.times(16) {
                        if st.den() == 1 {
                            bass_grid.insert(st.num(), e.at.to_f64());
                        } else if st.den() == 2 {
                            bass_32.insert(st.num()); // numerator in 32nds (odd)
                        }
                    }
                }
            }
            let mut written_kicks: BTreeMap<i64, f64> = BTreeMap::new();
            for e in &song.music.events {
                if matches!(
                    e.what,
                    What::Hit {
                        drum: Drum::Kick,
                        ..
                    }
                ) && let Some(who) = e.part.as_deref()
                    && machs.contains(who)
                    && !hushed
                        .iter()
                        .any(|&(a, b)| e.at.to_f64() >= a && e.at.to_f64() < b)
                {
                    let w = e.at.to_f64();
                    let sf = (w * 16.0).floor() as i64;
                    let frac = w * 16.0 - sf as f64;
                    if frac < 0.5 {
                        written_kicks
                            .entry(sf)
                            .and_modify(|x| *x = x.min(w))
                            .or_insert(w);
                    } else if bass_32.contains(&(2 * sf + 1)) {
                        s32 += 1;
                    }
                }
            }
            let mut played_kicks: Vec<f64> = Vec::new();
            for (name, part) in sc.parts() {
                if machs.contains(*name)
                    && let Part::Voiced { voice, .. } = part
                    && let Some(kv) = voice.any().downcast_ref::<Voiced<Kit>>()
                {
                    for n in &kv.notes {
                        if n.v.hit.drum == Drum::Kick {
                            played_kicks.push(n.at.to_f64());
                        }
                    }
                }
            }
            for (&sf, &b_t) in &bass_grid {
                if !written_kicks.contains_key(&sf) {
                    continue;
                }
                if let Some(k_t) = played_kicks
                    .iter()
                    .copied()
                    .min_by(|x, y| (x - b_t).abs().total_cmp(&(y - b_t).abs()))
                {
                    pairs += 1;
                    if (k_t - b_t).abs() * ms_per_bar > 3.0 {
                        over3 += 1;
                    }
                }
            }
            for (&sf, &w_t) in &written_kicks {
                if song.swing > 50.0 && sf.rem_euclid(2) == 1 {
                    continue; // swung odd kick legitimately shifts later
                }
                if let Some(k_t) = played_kicks
                    .iter()
                    .copied()
                    .min_by(|x, y| (x - w_t).abs().total_cmp(&(y - w_t).abs()))
                {
                    if (k_t - w_t) * ms_per_bar > 5.0 {
                        pulled_late += 1;
                    }
                }
            }
        }
        tot_pairs += pairs;
        tot_over3 += over3;
        tot_pulled_late += pulled_late;
        both_32nd += s32;
        println!(
            "{genre:11}/{style:9}: pairs={pairs:5} >3ms={over3:3} pulled_late>5ms={pulled_late:3} both_on_32nd={s32}"
        );
    }
    println!(
        "TOTAL: pairs={tot_pairs} >3ms={tot_over3} pulled_late>5ms={tot_pulled_late} both_on_32nd={both_32nd}"
    );

    println!("\n=== 2. ODD-16TH NON-BASS (MELODY/CHORDS/COLOUR) IN PHONK, ATLANTA, DRAG ===");
    for &(genre, style) in &[
        ("trap", "phonk"),
        ("trap", "atlanta"),
        ("witch house", "drag"),
    ] {
        let (
            mut sw_songs,
            mut bass_odd,
            mut other_odd_nonfree,
            mut other_odd_free,
            mut coinc_with_bass,
            mut coinc_with_kick,
        ) = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
        let mut by_part: BTreeMap<String, usize> = BTreeMap::new();
        let mut seed_scores: Vec<(usize, u64, f64, usize, usize)> = Vec::new();
        for seed in 93040..93080u64 {
            let page = vau::page_as(genre, style, seed).expect("page");
            let song = vau::song("p", &page, vau::shelf).expect("song");
            if song.swing <= 50.0 {
                continue;
            }
            sw_songs += 1;
            let hushed = hush_spans(&song.music);
            let basses: BTreeSet<&str> = song
                .players
                .iter()
                .filter(|p| p.chair == Kind::Bass)
                .map(|p| &*p.name)
                .collect();
            let machs: BTreeSet<&str> = song
                .players
                .iter()
                .filter(|p| matches!(p.instrument, Instrument::Kit(_)) && !p.sits_at_a_kit())
                .map(|p| &*p.name)
                .collect();
            let mut b_odd_steps: BTreeSet<i64> = BTreeSet::new();
            let mut k_odd_steps: BTreeSet<i64> = BTreeSet::new();
            for e in &song.music.events {
                if hushed
                    .iter()
                    .any(|&(a, b)| e.at.to_f64() >= a && e.at.to_f64() < b)
                {
                    continue;
                }
                let sf = (e.at.to_f64() * 16.0).floor() as i64;
                if sf.rem_euclid(2) != 1 {
                    continue;
                }
                if matches!(e.what, What::Note { .. })
                    && let Some(who) = e.part.as_deref()
                    && basses.contains(who)
                {
                    b_odd_steps.insert(sf);
                    bass_odd += 1;
                }
                if matches!(
                    e.what,
                    What::Hit {
                        drum: Drum::Kick,
                        ..
                    }
                ) && let Some(who) = e.part.as_deref()
                    && machs.contains(who)
                {
                    k_odd_steps.insert(sf);
                }
            }
            let (mut s_coinc_b, mut s_other_nf) = (0usize, 0usize);
            for e in &song.music.events {
                if hushed
                    .iter()
                    .any(|&(a, b)| e.at.to_f64() >= a && e.at.to_f64() < b)
                {
                    continue;
                }
                if matches!(e.what, What::Note { .. })
                    && let Some(who) = e.part.as_deref()
                    && !basses.contains(who)
                {
                    let sf = (e.at.to_f64() * 16.0).floor() as i64;
                    if sf.rem_euclid(2) == 1 {
                        if e.pull == Pull::Free {
                            other_odd_free += 1;
                        } else {
                            other_odd_nonfree += 1;
                            s_other_nf += 1;
                            *by_part.entry(who.to_string()).or_default() += 1;
                            if b_odd_steps.contains(&sf) {
                                coinc_with_bass += 1;
                                s_coinc_b += 1;
                            }
                            if k_odd_steps.contains(&sf) {
                                coinc_with_kick += 1;
                            }
                        }
                    }
                }
            }
            seed_scores.push((
                b_odd_steps.len() + s_coinc_b * 2,
                seed,
                song.swing,
                b_odd_steps.len(),
                s_other_nf,
            ));
        }
        seed_scores.sort_by(|a, b| b.0.cmp(&a.0));
        println!(
            "{genre}/{style}: swung={sw_songs}/40 bass_odd={bass_odd} nonbass_odd(nonfree={other_odd_nonfree}, free={other_odd_free}) coinc_with_bass={coinc_with_bass} coinc_with_kick={coinc_with_kick}"
        );
        println!("  nonfree odd by part: {by_part:?}");
        println!(
            "  top 5 seeds (score, seed, swing, bass_odd_steps, nonbass_odd): {:?}",
            &seed_scores[..seed_scores.len().min(5)]
        );
    }
}
