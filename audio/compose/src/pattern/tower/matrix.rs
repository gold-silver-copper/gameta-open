//! Compositions for the listening pack and the cross-band laws.
use super::catalog::{BAROQUE, BLACK_METAL, DUBSTEP, THALL, TRAP};
use super::genre::GenreSpec;
use super::{Band, TowerLock, cello, compose, tape};
use crate::pattern::score::Score;
use crate::pattern::time::Refused;

/// One complete listening example. The score and the listening pack use
/// the same seed, length and assignment as the acoustic tests.
pub struct Piece {
    pub name: &'static str,
    pub spec: GenreSpec,
    pub band: fn() -> Band,
}

impl Piece {
    pub fn score(&self) -> Result<Score<TowerLock>, Refused> {
        let (score, _) = compose::perform(&self.spec, &(self.band)(), 2, Some(40.0))?;
        Ok(score)
    }
}

pub const FLAGSHIPS: [Piece; 4] = [
    Piece {
        name: "breakcore-baroque",
        spec: BAROQUE,
        band: || tape::breakcore_chopped(1),
    },
    Piece {
        name: "chamber-thall",
        spec: THALL,
        band: cello::chamber,
    },
    Piece {
        name: "classical-trap",
        spec: GenreSpec {
            rhythm: TRAP.rhythm,
            band: TRAP.band,
            ..BAROQUE
        },
        band: || TRAP.band.build_seeded(2),
    },
    Piece {
        name: "metal-dubstep",
        spec: GenreSpec {
            voices: THALL.voices,
            band: DUBSTEP.band,
            ..BLACK_METAL
        },
        band: || DUBSTEP.band.build_seeded(2),
    },
];

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::pattern::line::Line;
    use crate::pattern::score::Part;
    use crate::pattern::time::Q;
    use crate::pattern::tower::catalog::{ALL_BANDS, ALL_GENRES};
    use crate::pattern::tower::compose::{compose, perform};
    use crate::pattern::tower::listen::{Critique, listen};
    use crate::pattern::tower::{Arrangement, Report};
    use std::collections::BTreeSet;

    // Independently recover the performed lines. A lost note cannot be
    // covered by a second copy of another at a different time or pitch.
    fn accounting(
        arr: &Arrangement,
        score: &Score<TowerLock>,
        reports: &[Report],
    ) -> (usize, usize) {
        let mut expected = Vec::new();
        let mut actual = Vec::new();
        let mut given = 0;
        let mut missed = 0;
        assert_eq!(arr.tracks.len(), reports.len());
        for (track, r) in arr.tracks.iter().zip(reports) {
            assert_eq!(
                (r.name, r.role, r.given),
                (track.name, track.role, track.music.count())
            );
            let lost: BTreeSet<_> = r.missed.iter().map(|x| x.0).collect();
            assert_eq!(r.missed.len(), lost.len());
            assert!(lost.iter().all(|i| *i < r.given));
            given += r.given;
            missed += lost.len();
            match &track.music {
                Line::Notes(_, voices) => {
                    assert_eq!(voices.len(), r.voices.len());
                    let mut i = 0;
                    for (voice, seat) in voices.iter().zip(&r.voices) {
                        let mut until = Q::ZERO;
                        for n in voice {
                            assert!(n.at >= until && n.len > Q::ZERO);
                            until = n.at.plus(n.len).unwrap();
                            let section = arr
                                .plan
                                .sections
                                .iter()
                                .find(|s| s.span.holds(n.at))
                                .unwrap();
                            assert!(
                                section.active.contains(track.role) && until <= section.span.to()
                            );
                            if !lost.contains(&i) {
                                let seat = seat.as_ref().unwrap();
                                let pitch = n.v.pitch + (12 * seat.octaves) as f32;
                                expected.push((seat.part, n.at, n.len, pitch.to_bits(), "note"));
                            }
                            i += 1;
                        }
                    }
                }
                Line::Drums(ns) => {
                    for (i, n) in ns.iter().enumerate() {
                        if !lost.contains(&i) {
                            expected.push((track.name, n.at, n.len, 0, n.v.drum.word()));
                        }
                    }
                }
                Line::Sweeps(ns) => {
                    for (i, n) in ns.iter().enumerate() {
                        if !lost.contains(&i) {
                            expected.push((track.name, n.at, n.len, 0, "sweep"));
                        }
                    }
                }
            }
        }
        for (name, _, part) in score.parts() {
            // Tape is an edit of a performance. Account for the original
            // hits at the recording boundary, not the repeated and reversed
            // slices in playback. Check that the edit addresses this reel.
            if let Part::Tape { tape, .. } = part {
                let slices = tape.take.length.over(tape.grid).unwrap().floor() as usize;
                assert!(!tape.phrases.is_empty());
                assert!(tape.phrases.iter().any(|p| !p.plays.is_empty()));
                for phrase in &tape.phrases {
                    assert!(phrase.ground.iter().all(|i| *i < slices));
                }
                for player in &tape.take.players {
                    let Line::Drums(ns) = player.music(tape.take.bpm.get()).unwrap() else {
                        panic!("not a drum reel")
                    };
                    for n in ns {
                        actual.push((*name, n.at, n.len, 0, n.v.drum.word()));
                    }
                }
                continue;
            }
            match part.line(score.chart.bpm.get()).unwrap() {
                Line::Notes(_, voices) => {
                    for n in voices.iter().flatten() {
                        actual.push((*name, n.at, n.len, n.v.pitch.to_bits(), "note"));
                    }
                }
                Line::Drums(ns) => {
                    for n in ns {
                        actual.push((*name, n.at, n.len, 0, n.v.drum.word()));
                    }
                }
                Line::Sweeps(ns) => {
                    for n in ns {
                        actual.push((*name, n.at, n.len, 0, "sweep"));
                    }
                }
            }
        }
        expected.sort();
        actual.sort();
        assert_eq!(actual, expected);
        assert_eq!(given, actual.len() + missed);
        (given, missed)
    }

    fn cpu() -> Option<u64> {
        std::fs::read_to_string("/proc/thread-self/schedstat")
            .ok()?
            .split_whitespace()
            .next()?
            .parse()
            .ok()
    }

    pub(in crate::pattern::tower) fn check(
        spec: &GenreSpec,
        band: Band,
        seed: u64,
        label: &str,
        target: Option<f32>,
    ) {
        let arr = compose(spec, seed, target).unwrap();
        assert_eq!(arr, compose(spec, seed, target).unwrap());
        arr.plan.validate().unwrap();
        let (score, reports) = band.perform(&arr).unwrap();
        let (again, second) = perform(spec, &band, seed, target).unwrap();
        assert_eq!(score, again);
        assert_eq!(reports, second);
        let (given, missed) = accounting(&arr, &score, &reports);
        let start = std::time::Instant::now();
        let before = cpu();
        // Includes lowering, mixing and collecting the entire stereo result.
        let audio = crate::pattern::measure::render(&score, 0.0).unwrap();
        let elapsed = before.zip(cpu()).map_or_else(
            || start.elapsed().as_secs_f64(),
            |(a, b)| b.saturating_sub(a) as f64 * 1e-9,
        );
        let seconds = audio.len() as f64 / (2.0 * f64::from(crate::pattern::lower::RATE));
        let mut reasons = std::collections::BTreeMap::new();
        for (_, why) in reports.iter().flat_map(|r| &r.missed) {
            *reasons.entry(*why).or_insert(0usize) += 1;
        }
        println!(
            "genre {} {label} {} given {given} missed {missed} cpu {:.4} {reasons:?}",
            spec.name,
            band.name,
            elapsed / seconds
        );
        assert!(elapsed < seconds);
        assert!(audio.iter().all(|v| v.is_finite()) && audio.iter().any(|v| v.abs() > 1e-4));
    }

    const LENGTH: Option<f32> = Some(12.0);

    fn check_structural(spec: &GenreSpec, band: Band, seed: u64, target: Option<f32>) {
        let arr = compose(spec, seed, target).unwrap();
        assert_eq!(arr, compose(spec, seed, target).unwrap());
        arr.plan.validate().unwrap();
        let (score, reports) = band.perform(&arr).unwrap();
        let (again, second) = perform(spec, &band, seed, target).unwrap();
        assert_eq!(score, again);
        assert_eq!(reports, second);
        accounting(&arr, &score, &reports);
    }

    #[test]
    fn every_genre_and_band_accounts_and_native_renders() {
        for spec in ALL_GENRES {
            for (_, build) in ALL_BANDS {
                check_structural(spec, build(), 1, LENGTH);
            }
            check(spec, spec.band.build_seeded(1), 1, spec.name, LENGTH);
        }
    }

    #[test]
    fn hear_the_four_crosses() {
        for piece in FLAGSHIPS {
            let score = piece.score().unwrap();
            // Hearing exposes wall time. Bound the calling thread instead
            // on Linux; including the analysis makes this conservative.
            let before = cpu();
            let hearing = listen(&score).unwrap();
            let cost = before
                .zip(cpu())
                .map_or(hearing.render_cpu_ratio, |(a, b)| {
                    b.saturating_sub(a) as f32 * 1e-9 / hearing.duration_secs
                });
            let critique = Critique::of(&hearing, &score.chart);
            println!(
                "{} {:.2} s {:.2} LUFS {:.3} dBTP crest {:.2} dB contrast {:?} LU render wall {:.4} s/s listen CPU {cost:.4} s/s {:?}",
                piece.name,
                hearing.duration_secs,
                hearing.integrated_lufs,
                hearing.true_peak_dbtp,
                hearing.crest_db,
                hearing.hard_vs_quiet_lu,
                hearing.render_cpu_ratio,
                critique.faults
            );
            assert!(critique.is_clean(), "{} {:?}", piece.name, critique.faults);
            assert_eq!(hearing.non_finite_samples, 0);
            assert_eq!(hearing.silent_hard_sections, 0);
            assert!(hearing.integrated_lufs.is_finite() && hearing.integrated_lufs > -70.0);
            assert!(cost < 1.0, "{}: {cost} s/s", piece.name);
        }
    }

    // Ignore velocity, duration, automation and absolute time: even if
    // everything is played with the same touch, is the music different?
    type Attacks = std::collections::BTreeMap<(u8, Q, u32), usize>;
    fn attacks(arr: &Arrangement, start: Q, bars: i64) -> Attacks {
        let end = start.plus(Q::bars(bars)).unwrap();
        let mut bag = Attacks::new();
        for t in &arr.tracks {
            let mut add = |at: Q, what| {
                if at >= start && at < end {
                    *bag.entry((t.role as u8, at.minus(start).unwrap(), what))
                        .or_default() += 1;
                }
            };
            match &t.music {
                Line::Notes(_, voices) => {
                    for n in voices.iter().flatten() {
                        add(n.at, n.v.pitch.to_bits());
                    }
                }
                Line::Drums(ns) => {
                    for n in ns {
                        add(n.at, n.v.drum as u32);
                    }
                }
                Line::Sweeps(_) => {}
            }
        }
        bag
    }

    fn divergence(a: &Attacks, b: &Attacks) -> f64 {
        let shared: usize = a
            .iter()
            .map(|(k, n)| (*n).min(b.get(k).copied().unwrap_or(0)))
            .sum();
        let union = a.values().sum::<usize>() + b.values().sum::<usize>() - shared;
        1.0 - shared as f64 / union.max(1) as f64
    }

    #[test]
    fn every_record_has_a_band_and_develops_its_phrases() {
        use crate::pattern::score::Role;
        for spec in ALL_GENRES {
            let mut tempos = BTreeSet::new();
            let mut keys = BTreeSet::new();
            let mut players = BTreeSet::new();
            let mut songs = Vec::new();
            let mut differences = Vec::new();
            let mut pairs = 0;
            let mut min_roles = usize::MAX;
            for seed in 1..=6 {
                let arr = compose(spec, seed, None).unwrap();
                assert!(!songs.contains(&arr.tracks));
                tempos.insert(arr.plan.bpm.milli());
                keys.insert(arr.plan.key);
                let roles: BTreeSet<_> = arr
                    .tracks
                    .iter()
                    .filter(|t| t.music.count() > 0 && !matches!(t.music, Line::Sweeps(_)))
                    .map(|t| t.role as u8)
                    .collect();
                min_roles = min_roles.min(roles.len());
                assert_eq!(roles.len(), 6, "{} {seed}", spec.name);
                let band = spec.band.build_seeded(seed);
                let (score, reports) = band.perform(&arr).unwrap();
                assert_eq!(
                    (score.clone(), reports.clone()),
                    spec.band.build_seeded(seed).perform(&arr).unwrap()
                );
                accounting(&arr, &score, &reports);
                let lineup: Vec<_> = reports
                    .iter()
                    .filter_map(|r| r.voices.first()?.as_ref().map(|v| (r.role as u8, v.seat)))
                    .collect();
                assert!(
                    players.insert(lineup.clone()),
                    "{} seed {seed} repeated {lineup:?}",
                    spec.name
                );
                let hard: Vec<_> = arr
                    .plan
                    .sections
                    .iter()
                    .filter(|s| s.role == Role::Hard)
                    .map(|s| s.span)
                    .collect();
                assert!(hard.len() >= 2);
                // Compare equal-length openings, not a longer return's extra tail.
                let bars = hard[0].len().unwrap().min(hard[1].len().unwrap()).floor();
                let a = attacks(&arr, hard[0].from(), bars);
                let b = attacks(&arr, hard[1].from(), bars);
                let d = divergence(&a, &b);
                assert!(d > 0.1, "{} {seed} unchanged return {d}", spec.name);
                differences.push(d);
                for span in hard {
                    for offset in (0..=span.len().unwrap().floor() - 8).step_by(4) {
                        let start = span.from().plus(Q::bars(offset)).unwrap();
                        let first = attacks(&arr, start, 4);
                        let second = attacks(&arr, start.plus(Q::bars(4)).unwrap(), 4);
                        assert!(
                            first != second,
                            "{} {seed} repeated four bars at {start:?}",
                            spec.name
                        );
                        pairs += 1;
                    }
                }
                songs.push(arr.tracks);
            }
            assert!(tempos.len() > 1 && keys.len() > 1);
            println!(
                "rich {}: {min_roles} roles {} tempos {} keys {} lineups {pairs} adjacent pairs divergence {differences:.3?}",
                spec.name,
                tempos.len(),
                keys.len(),
                players.len()
            );
        }
    }

    #[test]
    fn the_sub_and_the_band_answer_each_build() {
        use crate::pattern::score::Role;
        for seed in 1..=6 {
            let arr = compose(&DUBSTEP, seed, None).unwrap();
            let (s, reports) = DUBSTEP.band.build_seeded(seed).perform(&arr).unwrap();
            let (_, _, Part::Wobble(w)) = s.parts().iter().find(|t| t.0 == "bass").unwrap() else {
                panic!("no sub player")
            };
            let mouth = w.mouth.as_ref().unwrap();
            let mut rates = Vec::new();
            for section in &arr.plan.sections {
                let span = section.span;
                let periods: Vec<_> = mouth
                    .periods
                    .iter()
                    .filter_map(|&(at, period)| span.holds(at).then_some(period))
                    .collect();
                match section.role {
                    Role::Lift => {
                        assert!(arr.tracks.iter().any(|t|matches!(&t.music,Line::Sweeps(v) if v.iter().any(|n| n.at==span.from() && n.len==span.len().unwrap()))));
                        let rolls: Vec<_> = arr
                            .tracks
                            .iter()
                            .filter_map(|t| match &t.music {
                                Line::Drums(d) => Some(d),
                                _ => None,
                            })
                            .flatten()
                            .filter(|n| {
                                span.holds(n.at) && n.v.drum == synth::instruments::node::Drum::Snare
                            })
                            .filter_map(|n| n.v.roll)
                            .collect();
                        assert!(rolls.len() >= 2 && rolls.first() < rolls.last());
                        assert!(!periods.is_empty() && periods.first() > periods.last());
                    }
                    Role::Hard => {
                        for track in arr
                            .tracks
                            .iter()
                            .filter(|t| !matches!(t.music, Line::Sweeps(_)))
                        {
                            assert!(
                                track.music.overlaps(span).unwrap(),
                                "missing {} in drop",
                                track.name
                            );
                        }
                        assert!(periods.windows(2).any(|x| x[0] != x[1]));
                        for curve in [&mouth.depth, &w.fold, &w.throat, &w.drive] {
                            let mut values = curve
                                .points()
                                .iter()
                                .filter(|x| span.holds(x.0))
                                .map(|x| x.1);
                            let first = values.next().unwrap();
                            assert!(values.any(|v| (v - first).abs() > 0.01));
                        }
                        rates.push(periods);
                    }
                    _ => {}
                }
            }
            assert!(
                reports
                    .iter()
                    .filter(|r| r.role == synth::instruments::Kind::Bass)
                    .all(|r| r.missed.is_empty())
            );
            assert!(rates.len() >= 2 && rates[0] != rates[1]);
        }
    }
}
