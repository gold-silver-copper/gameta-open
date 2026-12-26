//! Count odd-sixteenth `Kind::Bass` notes & coincident machine-kick pairs in
//! swung songs (40 songs/style, seeds 93040..93080): how many bass notes and
//! kick+bass pairs sit on odd sixteenths, how far off the swing (ms) they sit
//! today, and how many bass notes have slides or tight back-to-back boundaries.

use compose::vau;
use compose::vau::music::{Music, What};
use compose::vau::play::Instrument;
use std::collections::{BTreeMap, BTreeSet};
use synth::instruments::Kind;
use synth::instruments::node::Drum;

fn hush_spans(m: &Music) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for e in m.events.iter().filter(|e| e.what == What::Hush) {
        if let Ok(end) = e.at.plus(e.len) {
            out.push((e.at.to_f64(), end.to_f64()));
        }
    }
    out
}

fn swing_shift_sixteenths(at_bars: f64, swing: f64) -> f64 {
    let late = (2.0 * (swing - 50.0) / 100.0).clamp(0.0, 0.9);
    if late <= 0.0 {
        return 0.0;
    }
    let six = at_bars * 16.0;
    let pair = 2.0 * (six.floor() / 2.0).floor();
    let into = six - pair;
    let new_into = if into < 1.0 {
        into * (1.0 + late)
    } else {
        1.0 + late + (into - 1.0) * (1.0 - late)
    };
    new_into - into
}

fn main() {
    let targets: &[(&str, Option<&str>)] = &[
        ("trap", Some("phonk")),
        ("trap", Some("pluggnb")),
        ("trap", Some("atlanta")),
        ("breakcore", Some("neurofunk")),
        ("breakcore", Some("lolicore")),
        ("breakcore", Some("mashcore")),
        ("breakcore", Some("melodic")),
        ("breakcore", Some("gaze")),
        ("witch house", Some("drag")),
        ("living", None),
    ];

    println!(
        "style\tswung_songs\tbass_tot\tbass_odd\tpair_odd\tkick_odd_solo\tmed_off_ms\tmax_off_ms\todd_slides\todd_touch"
    );
    for &(genre, style) in targets {
        let (
            mut swung_songs,
            mut bass_tot,
            mut bass_odd,
            mut pair_odd,
            mut kick_odd_solo,
            mut odd_slides,
            mut odd_touch,
        ) = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
        let mut offs_ms: Vec<f64> = Vec::new();
        for seed in 93040..93080u64 {
            let page = match style {
                Some(s) => vau::page_as(genre, s, seed).expect("page"),
                None => vau::piece(genre, seed).expect("piece").page,
            };
            let song = vau::song("p", &page, vau::shelf).expect("song");
            if song.swing <= 50.0 {
                continue;
            }
            swung_songs += 1;
            let ms_per_six = (240_000.0 / f64::from(song.bpm)) / 16.0;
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
            let mut mach_kick_steps: BTreeSet<i64> = BTreeSet::new();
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
                    let sf = (e.at.to_f64() * 16.0).floor() as i64;
                    mach_kick_steps.insert(sf);
                }
            }
            let mut bass_by_part: BTreeMap<&str, Vec<(f64, f64, bool)>> = BTreeMap::new();
            let mut bass_steps: BTreeSet<i64> = BTreeSet::new();
            for e in &song.music.events {
                if let What::Note { bend, .. } = e.what
                    && let Some(who) = e.part.as_deref()
                    && basses.contains(who)
                    && !hushed
                        .iter()
                        .any(|&(a, b)| e.at.to_f64() >= a && e.at.to_f64() < b)
                {
                    let at = e.at.to_f64();
                    let len = e.len.to_f64();
                    let sf = (at * 16.0).floor() as i64;
                    bass_tot += 1;
                    bass_steps.insert(sf);
                    bass_by_part
                        .entry(who)
                        .or_default()
                        .push((at, at + len, bend != 0.0));
                    if sf.rem_euclid(2) == 1 {
                        bass_odd += 1;
                        let shift_ms = swing_shift_sixteenths(at, song.swing) * ms_per_six;
                        offs_ms.push(shift_ms);
                        if mach_kick_steps.contains(&sf) {
                            pair_odd += 1;
                        }
                        if bend != 0.0 {
                            odd_slides += 1;
                        }
                    }
                }
            }
            for &ks in &mach_kick_steps {
                if ks.rem_euclid(2) == 1 && !bass_steps.contains(&ks) {
                    kick_odd_solo += 1;
                }
            }
            for mut notes in bass_by_part.into_values() {
                notes.sort_by(|a, b| a.0.total_cmp(&b.0));
                for w in notes.windows(2) {
                    let sf = (w[0].0 * 16.0).floor() as i64;
                    if sf.rem_euclid(2) == 1 && (w[1].0 - w[0].1).abs() < 1e-6 {
                        odd_touch += 1;
                    }
                }
            }
        }
        offs_ms.sort_by(f64::total_cmp);
        let med = offs_ms.get(offs_ms.len() / 2).copied().unwrap_or(0.0);
        let max = offs_ms.last().copied().unwrap_or(0.0);
        let label = match style {
            Some(s) => format!("{genre}/{s}"),
            None => genre.to_string(),
        };
        println!(
            "{label:20}\t{swung_songs:2}/40\t{bass_tot:6}\t{bass_odd:5}\t{pair_odd:5}\t{kick_odd_solo:5}\t{med:5.2}\t{max:5.2}\t{odd_slides:5}\t{odd_touch:5}"
        );
    }
}
