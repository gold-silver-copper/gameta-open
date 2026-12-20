//! Compositions for the listening pack and the cross-band laws.
use super::catalog::{BAROQUE, BLACK_METAL, DUBSTEP, THALL, TRAP};
use super::genre::GenreSpec;
use super::{Band, TowerLock, cello, compose, tape};
use crate::score::Score;
use crate::time::Refused;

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
        band: || TRAP.band.build(),
    },
    Piece {
        name: "metal-dubstep",
        spec: GenreSpec {
            voices: THALL.voices,
            band: DUBSTEP.band,
            ..BLACK_METAL
        },
        band: || DUBSTEP.band.build(),
    },
];

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::line::Line;
    use crate::score::Part;
    use crate::time::Q;
    use crate::tower::catalog::{ALL_BANDS, ALL_GENRES};
    use crate::tower::compose::{compose, perform};
    use crate::tower::listen::{Critique, listen};
    use crate::tower::{Arrangement, Report};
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

    pub(in crate::tower) fn check(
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
        let audio = crate::measure::render(&score, 0.0).unwrap();
        let elapsed = before.zip(cpu()).map_or_else(
            || start.elapsed().as_secs_f64(),
            |(a, b)| b.saturating_sub(a) as f64 * 1e-9,
        );
        let seconds = audio.len() as f64 / (2.0 * f64::from(crate::lower::RATE));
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

    const LENGTH: Option<f32> = Some(26.0);

    // Separate tests bound the time and memory of any one CI job. Use the
    // catalogue itself rather than a second list of genre constants.
    fn row(i: usize) {
        for (name, build) in ALL_BANDS {
            check(ALL_GENRES[i], build(), 1, name, LENGTH);
        }
    }
    #[test]
    fn trap() {
        row(0);
    }
    #[test]
    fn dubstep() {
        row(1);
    }
    #[test]
    fn thall() {
        row(2);
    }
    #[test]
    fn dungeon_synth() {
        row(3);
    }
    #[test]
    fn black_metal() {
        row(4);
    }
    #[test]
    fn baroque() {
        row(5);
    }
    #[test]
    fn breakcore() {
        row(6);
    }

    #[test]
    fn hear_the_four_crosses() {
        for piece in FLAGSHIPS {
            let score = piece.score().unwrap();
            // Hearing exposes wall time. Bound the calling thread instead
            // on Linux; including the analysis makes this conservative.
            let before = cpu();
            let hearing = listen(&score).unwrap();
            let cost = before.zip(cpu()).map_or(hearing.render_cpu_ratio, |(a, b)| {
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
            assert_eq!(hearing.non_finite_samples, 0);
            assert_eq!(hearing.silent_hard_sections, 0);
            assert!(hearing.integrated_lufs.is_finite() && hearing.integrated_lufs > -70.0);
            assert!(cost < 1.0, "{}: {cost} s/s", piece.name);
        }
    }
}
