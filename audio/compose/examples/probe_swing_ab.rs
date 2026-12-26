//! Candidate 31 Version A (bass + machine step swing) vs Version B (whole-band
//! swing excluding Kind::Pad) counts, safety checks, and equal-loudness (-14.0
//! LUFS) renders for blind listening (`phonk 93063`, `phonk 93052`, `drag 93048`).

use compose::pattern::lower::RATE;
use compose::pattern::measure::render;
use compose::pattern::score::{Part, Voiced};
use compose::vau;
use compose::vau::music::{Music, What};
use compose::vau::play::{Instrument, SwingScope, score, set_swing_scope};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Write;
use synth::instruments::Kind;
use synth::instruments::node::{Drum, Kit};

const RATE_F: f32 = RATE as f32;

fn hush_spans(m: &Music) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for e in m.events.iter().filter(|e| e.what == What::Hush) {
        if let Ok(end) = e.at.plus(e.len) {
            out.push((e.at.to_f64(), end.to_f64()));
        }
    }
    out
}

fn swung_f64(t: f64, swing: f64) -> f64 {
    let late = (2.0 * (swing - 50.0) / 100.0).clamp(0.0, 0.9);
    if late <= 0.0 {
        return t;
    }
    let six = t * 16.0;
    let pair = 2 * (six.floor() as i64).div_euclid(2);
    let into = six - pair as f64;
    let mapped = if into < 1.0 {
        into * (1.0 + late)
    } else {
        1.0 + late + (into - 1.0) * (1.0 - late)
    };
    let fine = (mapped * 256.0).round() / 256.0;
    (pair as f64 + fine) / 16.0
}

fn write_wav_lufs(path: &str, stereo: &[f32], target_lufs: f64) -> (f64, f64) {
    let raw = f64::from(dsp::measure::loudness(stereo, RATE_F));
    let mut gain = 10f64.powf((target_lufs - raw) / 20.0);
    let pk = stereo
        .iter()
        .map(|x| f64::from(x.abs()))
        .fold(0.0, f64::max);
    let max_gain = 10f64.powf(-1.0 / 20.0) / pk.max(1e-9);
    if gain > max_gain {
        gain = max_gain;
    }
    let scaled: Vec<f32> = stereo
        .iter()
        .map(|&x| (f64::from(x) * gain) as f32)
        .collect();
    let out_lufs = f64::from(dsp::measure::loudness(&scaled, RATE_F));
    let mut f = File::create(path).expect("create wav");
    let data_bytes = (scaled.len() * 2) as u32;
    f.write_all(b"RIFF").unwrap();
    f.write_all(&(36 + data_bytes).to_le_bytes()).unwrap();
    f.write_all(b"WAVEfmt ").unwrap();
    f.write_all(&16u32.to_le_bytes()).unwrap();
    f.write_all(&1u16.to_le_bytes()).unwrap();
    f.write_all(&2u16.to_le_bytes()).unwrap();
    f.write_all(&(RATE as u32).to_le_bytes()).unwrap();
    f.write_all(&((RATE * 4) as u32).to_le_bytes()).unwrap();
    f.write_all(&4u16.to_le_bytes()).unwrap();
    f.write_all(&16u16.to_le_bytes()).unwrap();
    f.write_all(b"data").unwrap();
    f.write_all(&data_bytes.to_le_bytes()).unwrap();
    for &x in &scaled {
        let s = (x.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        f.write_all(&s.to_le_bytes()).unwrap();
    }
    (raw, out_lufs)
}

fn main() {
    println!("=== 1. 40-SONG ODD-16TH COINCIDENCE & SWING-LOCK VERIFICATION (93040..93080) ===");
    let styles: &[(&str, Option<&str>)] = &[
        ("trap", Some("phonk")),
        ("trap", Some("atlanta")),
        ("witch house", Some("drag")),
        ("living", None),
        ("trap", Some("pluggnb")),
        ("breakcore", Some("neurofunk")),
    ];

    for &(genre, style) in styles {
        let mut swung_songs = 0usize;
        let mut bass_odd = 0usize;
        let mut nonbass_odd = 0usize;
        let mut coinc_bass = 0usize;
        let mut coinc_kick = 0usize;
        let mut by_part: BTreeMap<String, usize> = BTreeMap::new();
        let mut coinc_by_part: BTreeMap<String, usize> = BTreeMap::new();
        let mut bass_overlaps = 0usize;
        let mut broken_touches = 0usize;
        let mut ver_a_kb_gt3 = 0usize;
        let mut ver_b_kb_gt3 = 0usize;
        let mut ver_a_lost_drums = 0usize;
        let mut ver_b_lost_drums = 0usize;

        for seed in 93040..93080u64 {
            let page = match style {
                Some(s) => vau::page_as(genre, s, seed).expect("page"),
                None => vau::piece(genre, seed).expect("piece").page,
            };
            let song = vau::song("p", &page, vau::shelf).expect("song");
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
            if song.swing <= 50.0 || machs.is_empty() {
                continue;
            }
            swung_songs += 1;
            let ms_per_bar = 240_000.0 / f64::from(song.bpm);
            let hushed = hush_spans(&song.music);
            let is_hushed = |t: f64| hushed.iter().any(|&(a, b)| t >= a && t < b);
            let basses: BTreeSet<&str> = song
                .players
                .iter()
                .filter(|p| p.chair == Kind::Bass)
                .map(|p| &*p.name)
                .collect();
            let nonbass_band: BTreeSet<&str> = song
                .players
                .iter()
                .filter(|p| !matches!(p.chair, Kind::Bass | Kind::Pad | Kind::Drums))
                .map(|p| &*p.name)
                .collect();

            let mut bass_odd_steps: BTreeSet<i64> = BTreeSet::new();
            let mut kick_odd_steps: BTreeSet<i64> = BTreeSet::new();
            let mut bass_grid: BTreeMap<i64, f64> = BTreeMap::new();
            let mut w_kicks: BTreeMap<i64, f64> = BTreeMap::new();
            let mut w_others: Vec<(i64, Drum, f64)> = Vec::new();
            let mut bass_lines: BTreeMap<&str, Vec<(f64, f64)>> = BTreeMap::new();

            for e in &song.music.events {
                let t = e.at.to_f64();
                if is_hushed(t) {
                    continue;
                }
                let Some(who) = e.part.as_deref() else {
                    continue;
                };
                match e.what {
                    What::Note { .. } => {
                        if basses.contains(who) {
                            bass_lines
                                .entry(who)
                                .or_default()
                                .push((t, t + e.len.to_f64()));
                            if let Ok(st) = e.at.times(16)
                                && st.den() == 1
                            {
                                let sf = st.num();
                                bass_grid.insert(sf, t);
                                if sf.rem_euclid(2) == 1 {
                                    bass_odd += 1;
                                    bass_odd_steps.insert(sf);
                                }
                            }
                        }
                    }
                    What::Hit { drum, .. } if machs.contains(who) => {
                        let sf = (t * 16.0).floor() as i64;
                        if (t * 16.0 - sf as f64) < 0.5 {
                            if drum == Drum::Kick {
                                w_kicks.entry(sf).and_modify(|x| *x = x.min(t)).or_insert(t);
                                if sf.rem_euclid(2) == 1 {
                                    kick_odd_steps.insert(sf);
                                }
                            } else {
                                w_others.push((sf, drum, t));
                            }
                        }
                    }
                    _ => {}
                }
            }

            // Check monotone swing span safety on every bass line (no new overlaps, touching stays touching)
            for notes in bass_lines.values_mut() {
                notes.sort_by(|a, b| a.0.total_cmp(&b.0));
                for w in notes.windows(2) {
                    let (a0, a1) = w[0];
                    let (b0, _b1) = w[1];
                    if a1 <= b0 + 1e-9 {
                        let sa1 = swung_f64(a1, song.swing);
                        let sb0 = swung_f64(b0, song.swing);
                        if sa1 > sb0 + 1e-6 {
                            bass_overlaps += 1;
                        }
                        if (a1 - b0).abs() < 1e-6 && (sa1 - sb0).abs() > 1e-6 {
                            broken_touches += 1;
                        }
                    }
                }
            }

            // Count non-bass non-pad odd-16th notes (INCLUDING Pull::Free melody/cowbell!)
            for e in &song.music.events {
                if !matches!(e.what, What::Note { .. }) {
                    continue;
                }
                let t = e.at.to_f64();
                if is_hushed(t) {
                    continue;
                }
                let Some(who) = e.part.as_deref() else {
                    continue;
                };
                if !nonbass_band.contains(who) {
                    continue;
                }
                if let Ok(st) = e.at.times(16)
                    && st.den() == 1
                    && st.num().rem_euclid(2) == 1
                {
                    let sf = st.num();
                    nonbass_odd += 1;
                    *by_part.entry(who.to_string()).or_default() += 1;
                    if bass_odd_steps.contains(&sf) {
                        coinc_bass += 1;
                        *coinc_by_part.entry(who.to_string()).or_default() += 1;
                    }
                    if kick_odd_steps.contains(&sf) {
                        coinc_kick += 1;
                    }
                }
            }

            // Verify Version A and Version B lock metrics
            for (scope, kb_cnt, lost_cnt) in [
                (SwingScope::Bass, &mut ver_a_kb_gt3, &mut ver_a_lost_drums),
                (SwingScope::Band, &mut ver_b_kb_gt3, &mut ver_b_lost_drums),
            ] {
                set_swing_scope(scope);
                let (sc, _) = score(&song).expect("score");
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

                for (&sf, &b_t) in &bass_grid {
                    if !w_kicks.contains_key(&sf) {
                        continue;
                    }
                    let exp_b = swung_f64(b_t, song.swing);
                    if let Some(k_t) = p_kicks
                        .iter()
                        .copied()
                        .min_by(|a, b| (a - exp_b).abs().total_cmp(&(b - exp_b).abs()))
                        && (k_t - exp_b).abs() * ms_per_bar > 3.0
                    {
                        *kb_cnt += 1;
                    }
                }

                for &(sf, drum, w_o) in &w_others {
                    let Some(&w_k) = w_kicks.get(&sf) else {
                        continue;
                    };
                    if (w_o - w_k).abs() * ms_per_bar > 3.0 {
                        continue;
                    }
                    let exp = swung_f64(sf as f64 / 16.0, song.swing);
                    let pk = p_kicks
                        .iter()
                        .copied()
                        .min_by(|a, b| (a - exp).abs().total_cmp(&(b - exp).abs()));
                    let po = played
                        .iter()
                        .filter(|(d, _)| {
                            *d == drum
                                || (matches!(drum, Drum::Hat | Drum::OpenHat)
                                    && matches!(*d, Drum::Hat | Drum::OpenHat))
                        })
                        .map(|(_, t)| *t)
                        .min_by(|a, b| (a - exp).abs().total_cmp(&(b - exp).abs()));
                    if let (Some(k), Some(o)) = (pk, po)
                        && (k - exp).abs() * ms_per_bar < 40.0
                        && (o - exp).abs() * ms_per_bar < 40.0
                        && (o - k).abs() * ms_per_bar > 3.0
                    {
                        *lost_cnt += 1;
                    }
                }
            }
        }
        let label = match style {
            Some(s) => format!("{genre}/{s}"),
            None => genre.to_string(),
        };
        println!(
            "{label:20} swung={swung_songs:2}/40 bass_odd={bass_odd:4} nonbass_odd={nonbass_odd:4} coinc_bass={coinc_bass:3} coinc_kick={coinc_kick:3} | overlaps={bass_overlaps} broken_touch={broken_touches} | A(kb>3={ver_a_kb_gt3} lost={ver_a_lost_drums}) B(kb>3={ver_b_kb_gt3} lost={ver_b_lost_drums})"
        );
        if !by_part.is_empty() {
            println!(
                "  nonbass_odd by part: {by_part:?} | coinc_with_bass by part: {coinc_by_part:?}"
            );
        }
    }

    println!("\n=== 2. EQUAL-LOUDNESS (-14.0 LUFS) RENDERS FOR BLIND LISTENING ===");
    let targets: &[(&str, &str, u64, &str)] = &[
        ("trap", "phonk", 93063, "phonk_93063"),
        ("trap", "phonk", 93052, "phonk_93052"),
        ("witch house", "drag", 93048, "drag_93048"),
    ];

    for &(genre, style, seed, stem) in targets {
        let page = vau::page_as(genre, style, seed).expect("page");
        let song = vau::song("p", &page, vau::shelf).expect("song");
        let hushed = hush_spans(&song.music);
        let is_hushed = |t: f64| hushed.iter().any(|&(a, b)| t >= a && t < b);
        let mut odd_by_part: BTreeMap<String, usize> = BTreeMap::new();
        for e in &song.music.events {
            if matches!(e.what, What::Note { .. })
                && !is_hushed(e.at.to_f64())
                && let Some(who) = e.part.as_deref()
                && let Ok(st) = e.at.times(16)
                && st.den() == 1
                && st.num().rem_euclid(2) == 1
            {
                *odd_by_part.entry(who.to_string()).or_default() += 1;
            }
        }
        println!(
            "\n--- {stem} ({genre}/{style} #{seed}, bpm={}, swing={:.0}) odd-16th notes by part: {odd_by_part:?} ---",
            song.bpm, song.swing
        );

        let mut audios: Vec<(&str, Vec<f32>)> = Vec::new();
        for (tag, scope) in [
            ("today", SwingScope::Off),
            ("verA", SwingScope::Bass),
            ("verB", SwingScope::Band),
        ] {
            set_swing_scope(scope);
            let (sc, _) = score(&song).expect("score");
            let stereo = render(&sc, 2.0).expect("render");
            let fname = format!("{stem}_{tag}.wav");
            let (raw, out) = write_wav_lufs(&fname, &stereo, -14.0);
            println!(
                "  {fname:26} raw={raw:6.2} -> out={out:6.2} LUFS (len={:.1}s)",
                stereo.len() as f64 / (2.0 * f64::from(RATE_F))
            );
            audios.push((tag, stereo));
        }
        let max_diff = |a: &[f32], b: &[f32]| -> f32 {
            a.iter()
                .zip(b.iter())
                .map(|(x, y)| (x - y).abs())
                .fold(0.0f32, f32::max)
        };
        println!(
            "  max_diff: today_vs_A={:.5} today_vs_B={:.5} A_vs_B={:.5}",
            max_diff(&audios[0].1, &audios[1].1),
            max_diff(&audios[0].1, &audios[2].1),
            max_diff(&audios[1].1, &audios[2].1),
        );
    }
}
