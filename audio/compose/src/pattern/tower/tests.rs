mod diversity;
mod listen;
mod matrix;
pub(super) use matrix::check;

use super::*;
use crate::pattern::form::Placed;
use crate::pattern::score::{Out, Part, Strip, Struck, Vel, Voiced};
use crate::pattern::tests::audit::{account, dubstep_page, thall_page, trap_page};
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

fn cpu() -> Option<u64> {
    std::fs::read_to_string("/proc/thread-self/schedstat")
        .ok()?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

fn check_cross_band(name: &str, seed: u64, arr: Arrangement, render_band: usize) {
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
fn perform_native_pages_across_bands() {
    check_cross_band("thall", 1, thall_page(1), 1);
    check_cross_band("trap", 1, trap_page(1), 2);
    check_cross_band("dubstep", 1, dubstep_page(1), 0);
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
    let play = |p: &Plan, music: &Line| {
        let (Part::Wobble(w), _) = player
            .perform(
                music,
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
    let quiet = play(&p, &music);
    p.sections[0].energy = 0.9;
    let loud = play(&p, &music);
    // Compare the same beat with and without the offbeat attack. The
    // following beat draws its own rate; it need not be slower.
    let downbeat = Line::pitched(Kind::Bass, vec![note(Q::ZERO)]).unwrap();
    let single = play(&p, &downbeat).mouth.unwrap();
    let mouth = loud.mouth.unwrap();
    let (start, period) = mouth.periods[0];
    assert!(period < single.periods[0].1);
    assert_eq!(
        Q::sixteenths(2)
            .minus(start)
            .unwrap()
            .over(period)
            .unwrap()
            .den(),
        1
    );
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
    assert_eq!(account(&arr, &score, &reports), (2, 0));
    let [("wash", Part::Voiced { voice, .. })] = score.parts() else {
        panic!("the wash did not reach its riser");
    };
    let riser = voice
        .any()
        .downcast_ref::<Voiced<synth::instruments::node::Riser>>()
        .unwrap();
    let Line::Sweeps(written) = sweeps else {
        panic!("not sweeps")
    };
    for (input, output) in written.iter().zip(&riser.notes) {
        assert_eq!(output.v.vel, input.v.vel);
    }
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
