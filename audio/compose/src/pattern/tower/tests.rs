mod diversity;
mod listen;
mod matrix;
pub(super) use matrix::check;

use super::*;
use crate::pattern::form::Placed;
use crate::pattern::score::{Out, Strip, Struck, Vel};
use synth::instruments::node::{Drum, kit};

fn plan(roles: &[Role], bars: usize) -> Result<Plan, Refused> {
    let sections = roles
        .iter()
        .enumerate()
        .map(|(i, role)| PlannedSection {
            name: "section",
            role: *role,
            span: Span::new(Q::bars(i as i64), Q::bars(i as i64 + 1)).unwrap(),
            energy: 0.6,
            active: RoleMask::ALL,
        })
        .collect();
    Plan::new(
        Bpm::whole(120)?,
        0,
        Scale::Major,
        Q::bars(roles.len() as i64),
        sections,
        vec![BarChord::default(); bars],
        vec![],
    )
}

#[test]
fn plan_checks_the_whole_partition_before_composition() {
    use Role::*;
    assert!(plan(&[], 0).is_err());
    assert!(plan(&[Quiet, Close], 2).is_err());
    assert!(plan(&[Hard, Lift], 2).is_err());
    assert!(plan(&[Hard, Close, Hard], 3).is_err());
    assert!(plan(&[Hard], 0).is_err());
    assert!(plan(&[Hard], 2).is_err());
    let p = plan(&[Lift, Hard, Close], 3).unwrap();
    for (from, to) in [(0, 2), (2, 3), (1, 3)] {
        let mut sections = p.sections.clone();
        sections[1].span = Span::new(Q::bars(from), Q::bars(to)).unwrap();
        assert!(
            Plan::new(
                p.bpm,
                p.key,
                p.scale,
                p.end,
                sections,
                p.chords.clone(),
                vec![]
            )
            .is_err()
        );
    }
    for key in [-1, 12] {
        assert!(
            Plan::new(
                p.bpm,
                key,
                p.scale,
                p.end,
                p.sections.clone(),
                p.chords.clone(),
                vec![]
            )
            .is_err()
        );
    }
    let mut p = p;
    p.sections[0].energy = f32::NAN;
    assert!(p.validate().is_err());
}

#[test]
fn acoustic_sticking_is_bounded_machines_play_the_page() {
    let p = plan(&[Role::Hard], 1).unwrap();
    let notes: Vec<_> = [Drum::Snare, Drum::Crash, Drum::HighTom, Drum::Ride]
        .into_iter()
        .map(|drum| Placed {
            at: Q::ZERO,
            len: Q::sixteenths(1),
            v: Struck {
                drum,
                vel: Vel::pct::<92>(),
                tune: 0.0,
                roll: None,
            },
        })
        .collect();
    let music = Line::Drums(notes.clone());
    for (preset, acoustic) in [
        (kit::TIGHT, true),
        (kit::STAGE, true),
        (kit::TR808, false),
        (kit::TR909, false),
    ] {
        let out = Out::Strip(Strip::plain(synth::fx::desk::Track::PLAIN));
        let (part, report) = KitPlayer::new(preset, 1).perform(&music, &p, out).unwrap();
        let Part::Kit(k) = part else { panic!() };
        assert_eq!(k.notes.len() + report.missed.len(), notes.len());
        if acoustic {
            assert!(!k.notes.is_empty() && k.notes.len() <= 2);
            assert!(
                report
                    .missed
                    .iter()
                    .all(|(_, r)| matches!(r, Reason::Crowded | Reason::Reach | Reason::Fast))
            );
        } else {
            assert_eq!(k.notes, notes);
        }
    }
}

// Compare multisets, not totals. A duplicated note cannot hide an omission.
fn account(arr: &Arrangement, score: &Score, reports: &[Report]) -> (usize, usize) {
    let mut want = Vec::new();
    let mut got = Vec::new();
    let mut drums = Vec::new();
    let mut struck = Vec::new();
    let mut sweeps = Vec::new();
    let mut played_sweeps = Vec::new();
    let mut lost = 0;
    assert_eq!(arr.tracks.len(), reports.len());
    for (track, r) in arr.tracks.iter().zip(reports) {
        assert_eq!(r.name, track.name);
        assert_eq!(r.role, track.role);
        assert_eq!(r.given, track.music.count());
        let mut missed = std::collections::BTreeSet::new();
        for (i, _) in &r.missed {
            assert!(*i < r.given && missed.insert(*i));
        }
        lost += missed.len();
        match &track.music {
            Line::Notes(_, voices) => {
                assert_eq!(voices.len(), r.voices.len());
                let mut i = 0;
                for (voice, v) in voices.iter().zip(&r.voices) {
                    for n in voice {
                        if !missed.contains(&i) {
                            let seat = v.as_ref().unwrap();
                            want.push((
                                seat.part,
                                n.at,
                                n.len,
                                (n.v.pitch + (12 * seat.octaves) as f32).to_bits(),
                            ));
                        }
                        i += 1;
                    }
                }
            }
            Line::Sweeps(notes) => {
                for (i, n) in notes.iter().enumerate() {
                    if !missed.contains(&i) {
                        sweeps.push((
                            track.name,
                            n.at,
                            n.len,
                            n.v.from_hz.to_bits(),
                            n.v.to_hz.to_bits(),
                        ));
                    }
                }
            }
            Line::Drums(notes) => {
                for (i, n) in notes.iter().enumerate() {
                    if !missed.contains(&i) {
                        drums.push((track.name, n.at, n.len, n.v.drum.word()));
                    }
                }
            }
        }
    }
    for (name, part) in score.parts() {
        match part.line(score.chart.bpm.get()).unwrap() {
            Line::Notes(_, voices) => {
                for n in voices.iter().flatten() {
                    got.push((*name, n.at, n.len, n.v.pitch.to_bits()));
                }
            }
            Line::Sweeps(notes) => {
                for n in notes {
                    played_sweeps.push((
                        *name,
                        n.at,
                        n.len,
                        n.v.from_hz.to_bits(),
                        n.v.to_hz.to_bits(),
                    ));
                }
            }
            Line::Drums(notes) => {
                for n in notes {
                    struck.push((*name, n.at, n.len, n.v.drum.word()));
                }
            }
        }
    }
    want.sort();
    got.sort();
    drums.sort();
    struck.sort();
    assert_eq!(want, got);
    assert_eq!(drums, struck);
    sweeps.sort();
    played_sweeps.sort();
    assert_eq!(sweeps, played_sweeps);
    (want.len() + drums.len() + sweeps.len(), lost)
}

fn cpu() -> Option<u64> {
    std::fs::read_to_string("/proc/thread-self/schedstat")
        .ok()?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

fn lift_check(name: &str, seed: u64, source: Score, render_band: usize) {
    let arr = source.lift().unwrap();
    assert_eq!(arr.tracks.len(), source.parts().len());
    for (idx, band) in [electric(), electronic(), eight_oh_eight()]
        .into_iter()
        .enumerate()
    {
        let (score, reports) = band.perform(&arr).unwrap();
        let (again, second) = band.perform(&arr).unwrap();
        assert_eq!(score, again);
        assert_eq!(reports, second);
        let (played, _lost) = account(&arr, &score, &reports);
        assert!(played > 0, "{name} {seed} {}", band.name);
        if idx == render_band {
            let start = std::time::Instant::now();
            let before = cpu();
            let audio = crate::pattern::measure::render(&score, 0.0).unwrap();
            let cost = before.zip(cpu()).map_or_else(
                || start.elapsed().as_secs_f64(),
                |(a, b)| b.saturating_sub(a) as f64 * 1e-9,
            );
            let seconds = audio.len() as f64 / (2.0 * f64::from(crate::pattern::lower::RATE));
            assert!(
                cost < seconds,
                "{name} {seed} {}: {cost}/{seconds}",
                band.name
            );
            assert!(audio.iter().all(|x| x.is_finite()) && audio.iter().any(|x| x.abs() > 1e-4));
        }
    }
}

#[test]
fn lift_and_perform_cross_band_matrix() {
    lift_check(
        "thall",
        1,
        crate::pattern::write(crate::pattern::Genre::Thall, 1).unwrap(),
        1,
    );
    lift_check(
        "trap",
        1,
        crate::pattern::write(crate::pattern::Genre::Trap, 1).unwrap(),
        2,
    );
    lift_check(
        "dubstep",
        1,
        crate::pattern::write(crate::pattern::Genre::Dubstep, 1).unwrap(),
        0,
    );
}

#[test]
fn lift_keeps_published_harmony_and_every_written_part_beside_tape() {
    let s = crate::pattern::breakcore::breakcore(1, None).unwrap();
    let arr = s.lift().unwrap();
    let harmony = s.harmony().unwrap();
    assert_eq!(arr.plan.scale.pitch_classes(arr.plan.key), harmony.scale);
    assert_eq!(
        arr.plan
            .chords
            .iter()
            .map(|c| c.pitch_classes)
            .collect::<Vec<_>>(),
        harmony.bars
    );
    assert_eq!(
        arr.tracks.len(),
        s.parts()
            .iter()
            .filter(|p| !matches!(p.1, Part::Tape { .. }))
            .count()
    );
}

#[test]
fn the_mouth_follows_the_plan_and_the_next_attack() {
    use crate::pattern::line::{Intent, Note};
    let mut p = plan(&[Role::Hard], 1).unwrap();
    let player = WobblePlayer {
        name: "bass",
        role: Kind::Bass,
        preset: synth::instruments::node::wobble::GROWL,
        vowel: None,
    };
    let note = |at| Placed {
        at,
        len: Q::sixteenths(2),
        v: Note {
            pitch: 36.0,
            vel: Vel::pct::<80>(),
            intent: Intent::default(),
        },
    };
    let music = Line::pitched(Kind::Bass, vec![note(Q::ZERO), note(Q::sixteenths(2))]).unwrap();
    let play = |p: &Plan| {
        let (Part::Wobble(w), _) = player
            .perform(
                &music,
                p,
                Out::Strip(Strip::plain(synth::fx::desk::Track::LOW)),
            )
            .unwrap()
        else {
            panic!()
        };
        w
    };
    p.sections[0].energy = 0.1;
    let quiet = play(&p);
    p.sections[0].energy = 0.9;
    let loud = play(&p);
    let mouth = loud.mouth.unwrap();
    assert!(mouth.periods[0].1 < mouth.periods[1].1);
    assert!(mouth.depth.points()[0].1 > quiet.mouth.unwrap().depth.points()[0].1);
    assert!(loud.fold.points()[0].1 > quiet.fold.points()[0].1);
    assert!(loud.throat.points()[0].1 > quiet.throat.points()[0].1);
}

#[test]
fn sweeps_keep_both_endpoints_and_direction_or_are_reported() {
    use crate::pattern::line::Sweep;
    let sweeps = Line::Sweeps(
        [(250.0, 10000.0), (10000.0, 250.0)]
            .into_iter()
            .enumerate()
            .map(|(i, (from_hz, to_hz))| Placed {
                at: Q::bars(i as i64),
                len: Q::BAR,
                v: Sweep {
                    from_hz,
                    to_hz,
                    vel: Vel::pct::<70>(),
                },
            })
            .collect(),
    );
    let arr = Arrangement {
        plan: plan(&[Role::Lift, Role::Hard], 2).unwrap(),
        tracks: vec![Track::new("wash", sweeps.clone())],
    };
    let (score, reports) = electronic().perform(&arr).unwrap();
    assert_eq!(reports[0].given, 2);
    assert!(reports[0].missed.is_empty());
    assert_eq!(score.lift().unwrap().tracks[0].music, sweeps);
    let audio = crate::pattern::measure::render(&score, 0.0).unwrap();
    assert!(audio.iter().all(|v| v.is_finite()) && audio.iter().any(|v| v.abs() > 1e-4));
    let (_, reports) = electric().perform(&arr).unwrap();
    assert_eq!(
        reports[0].missed,
        vec![(0, Reason::NoSeat), (1, Reason::NoSeat)]
    );
}

#[test]
fn loudness_changes_the_press_not_the_performance() {
    for genre in catalog::ALL_GENRES {
        let mut band = genre.band;
        let press = |band: genre::BandSpec| band.build_seeded(301).desk.master;
        band.loudness_lu = 0.0;
        let reference = press(band);
        for lift in [-3.0, 3.0] {
            band.loudness_lu = lift;
            let master = press(band);
            assert!((master.makeup_db - reference.makeup_db) * lift > 0.0);
            assert_eq!(master.ceiling_db, reference.ceiling_db);
            assert_eq!(master.drive, reference.drive);
        }
    }
}

/// Density can thin the ornaments, never the half-time backbeat. Even a
/// one-bar drop (also a closing bar) has to establish the pocket.
#[test]
fn a_sparse_half_time_drop_keeps_beat_three() {
    for mut spec in [catalog::TRAP, catalog::DUBSTEP] {
        spec.rhythm.density = &[(Role::Hard, 0.0)];
        spec.rhythm.fill = 1.0;
        let mut p = compose::plan(&spec, 17, Some(45.0)).unwrap();
        p.sections = plan(&[Role::Hard], 1).unwrap().sections;
        p.end = Q::BAR;
        p.chords.truncate(1);
        let arr = compose::arrange(&spec, &p, 17).unwrap();
        let Line::Drums(notes) = &arr.tracks[0].music else {
            panic!("missing drum track")
        };
        assert!(
            notes
                .iter()
                .any(|n| n.at == Q::ratio::<1, 2>() && n.v.drum == Drum::Snare)
        );
    }
}

/// Suppressing starts must not stop ringing cymbals, move the feet, or
/// erase anything outside a long rest in the written rhythm part.
#[test]
fn the_drummer_leaves_long_riff_rests_open() {
    use synth::instruments::storm::Group;
    let mut unison = catalog::THALL;
    unison.voices.cymbal_rest = None;
    let mut omitted = 0;
    for seed in 1..=6 {
        let arr = compose::compose(&catalog::THALL, seed, None).unwrap();
        let uncut = compose::arrange(&unison, &arr.plan, seed).unwrap();
        let Line::Notes(_, voices) = &arr
            .tracks
            .iter()
            .find(|t| t.role == synth::instruments::Kind::Chords)
            .unwrap()
            .music
        else {
            panic!()
        };
        let Line::Drums(strokes) = &uncut.tracks[0].music else {
            panic!()
        };
        let mut want = Vec::new();
        for stroke in strokes {
            let at = stroke.at;
            if matches!(stroke.v.drum.group(), Group::Cymbals | Group::Hats)
                && arr
                    .plan
                    .sections
                    .iter()
                    .any(|s| s.role == Role::Hard && s.span.holds(at))
            {
                let end = voices
                    .iter()
                    .flatten()
                    .filter(|n| n.at <= at)
                    .map(|n| n.at.plus(n.len).unwrap())
                    .max()
                    .unwrap_or(Q::ZERO);
                let next = voices
                    .iter()
                    .flatten()
                    .filter(|n| n.at > at)
                    .map(|n| n.at)
                    .min()
                    .unwrap_or(arr.plan.end);
                if end <= at && next.minus(end).unwrap() > Q::ratio::<1, 8>() {
                    omitted += 1;
                    continue;
                }
            }
            want.push(stroke.clone());
        }
        assert_eq!(arr.tracks[0].music, Line::Drums(want));
    }
    assert!(omitted > 0);
}
