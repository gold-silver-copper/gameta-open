//! The laws: few, and none a snapshot. Bounds hold over several seeds; a
//! seed's own output is compared only with itself in the same run.

pub(super) mod audit;
mod measure;

use crate::pattern::lower::{RATE, lower};
use crate::pattern::score::{Part, Score, Wobble};
use crate::pattern::time::Q;
use crate::pattern::tower;
use synth::instruments::node::kit::Drum;

fn render(score: &Score) -> Vec<f32> {
    measure::render(score, 1.0).unwrap()
}

fn numbered(genre: &str, seed: u64) -> Score {
    crate::vau::piece(genre, seed).unwrap().score
}

#[test]
fn one_song_twice_is_the_same() {
    for genre in crate::vau::GENRES {
        let score = numbered(genre, 3);
        assert_eq!(score, numbered(genre, 3));
        if genre == "dubstep" {
            assert!(render(&score) == render(&score));
        }
    }
}

#[test]
fn seeded_songs_lower() {
    for seed in 1..=12 {
        for genre in crate::vau::GENRES {
            lower(&numbered(genre, seed)).unwrap_or_else(|e| panic!("{genre} {seed}: {e}"));
        }
    }
}

#[test]
fn every_worlds_takes_can_be_played() {
    let mut checked = std::collections::BTreeMap::new();
    for seed in 0..96 {
        let world = crate::vau::style("breakcore", seed).unwrap();
        let count = checked.entry(world.clone()).or_insert(0);
        if *count < 4 {
            let score = numbered("breakcore", seed);
            crate::pattern::lower::takes_play(&score)
                .unwrap_or_else(|e| panic!("{world} {seed}: {e}"));
            *count += 1;
        }
    }
    assert!(checked.values().all(|n| *n == 4), "{checked:?}");
}

/// Every genre says what its sections are for, and the same holds of all:
/// a song has a hard section, nothing that rises into what follows stands
/// last, and what closes a song comes after its last hard section.
#[test]
fn every_genres_form_says_what_its_sections_are_for() {
    use crate::pattern::score::{Role, Section};

    let law = |genre: &str, seed: u64, secs: &[Section]| {
        let roles: Vec<Role> = secs.iter().map(|s| s.role).collect();
        let last_hard = roles.iter().rposition(|r| *r == Role::Hard);
        assert!(last_hard.is_some(), "{genre} {seed}: no hard section");
        assert!(
            roles.last() != Some(&Role::Lift),
            "{genre} {seed}: it ends on a rise"
        );
        let close = roles.iter().position(|r| *r == Role::Close);
        assert!(
            close.is_none_or(|c| Some(c) > last_hard),
            "{genre} {seed}: it closes before its last hard section: {roles:?}"
        );
    };
    for seed in 1..=8u64 {
        for genre in crate::vau::GENRES {
            law(genre, seed, &numbered(genre, seed).chart.sections);
        }
    }
}

fn identity(s: &Score, slow: f64) -> [String; 4] {
    let form: Vec<String> = s
        .chart
        .sections
        .iter()
        .map(|x| format!("{}{:?}", x.name, x.span.len()))
        .collect();
    let first: Vec<String> = s
        .parts()
        .iter()
        .find_map(|(_, p)| match p {
            Part::Guitars(g) => Some(
                g.notes
                    .iter()
                    .take(12)
                    .map(|n| format!("{:?}{}", n.at, n.v.pitch.get()))
                    .collect(),
            ),
            Part::Wobble(w) => Some(
                w.notes
                    .iter()
                    .rev()
                    .take(12)
                    .map(|n| format!("{:?}{}", n.at, n.v.pitch.get()))
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_default();
    [
        form.join(" "),
        s.chart.key.to_string(),
        (s.chart.bpm.get() < slow).to_string(),
        first.join(","),
    ]
}

#[test]
fn two_seeds_differ_in_at_least_two_ways() {
    for (genre, slow) in [("thall", 116.), ("dubstep", 144.)] {
        for seed in 1..=10 {
            let a = identity(&numbered(genre, seed), slow);
            let b = identity(&numbered(genre, seed + 100), slow);
            assert!(
                a.iter().zip(&b).filter(|(x, y)| x != y).count() >= 2,
                "{genre} {seed}"
            );
        }
    }
}

// Exercise each of the page reader's bass sounds against the same short plan.
fn wobble_score(seed: u64) -> Score {
    use crate::pattern::score::Strip;
    use synth::instruments::Kind;
    let mut page = tower::compact_arrangement();
    page.tracks.retain(|t| t.role == Kind::Bass);
    let sounds = tower::genre::BASSES;
    let (_, sound) = sounds[seed as usize % sounds.len()];
    let band = sound.seat(
        tower::Band::with_desk("test", tower::plain_desk()),
        Kind::Bass,
        Strip::plain(synth::fx::desk::Track::LOW),
        seed,
    );
    band.perform(&page).unwrap().0
}

/// When the wub's mouth last started again at or before `t`: the last
/// change of its period, and that period.
fn restarted(periods: &[(Q, Q)], t: Q) -> (Q, Q) {
    let mut at = (Q::ZERO, Q::BAR);
    let mut last: Option<Q> = None;
    for (from, p) in periods {
        if *from > t {
            break;
        }
        if last != Some(*p) {
            at = (*from, *p);
            last = Some(*p);
        }
    }
    at
}

/// The wub restarts shut: every change of its rate falls on a whole number
/// of the cycles of the rate before it, so its mouth is shut on both sides;
/// and every note the bass strikes out of silence finds the mouth shut (a
/// slow rate does not run open across a rest).
#[test]
fn the_wub_steps_on_whole_cycles() {
    for seed in 1..=16u64 {
        let s = wobble_score(seed);
        for (_, p) in s.parts() {
            if let Part::Wobble(w) = p {
                let periods = &w.mouth.as_ref().unwrap().periods;
                for pair in periods.windows(2) {
                    let ((a, period), (b, _)) = (pair[0], pair[1]);
                    let cycles = b.minus(a).unwrap().over(period).unwrap();
                    assert_eq!(
                        cycles.den(),
                        1,
                        "seed {seed}: a rate change at {b:?} mid-cycle"
                    );
                }
                for n in &w.notes {
                    let after_rest = !w
                        .notes
                        .iter()
                        .any(|m| m.at < n.at && m.at.plus(m.len).unwrap() >= n.at);
                    if !after_rest {
                        continue;
                    }
                    let (from, period) = restarted(periods, n.at);
                    let phase = n.at.minus(from).unwrap().over(period).unwrap();
                    assert_eq!(
                        phase.den(),
                        1,
                        "seed {seed}: a note at {:?} after a rest finds the mouth open",
                        n.at
                    );
                }
            }
        }
    }
}

/// The bass's own mouth over one held note must not jump as its rate changes.
#[test]
fn the_wub_does_not_jump() {
    let rate = RATE as f32;
    for seed in 0..tower::genre::BASSES.len() as u64 {
        let s = wobble_score(seed);
        let bpm = s.chart.bpm.get();
        let Part::Wobble(w) = &s.parts()[0].1 else {
            panic!("missing bass")
        };
        let held = control(&s, w, Q::ZERO).unwrap();
        let frames: Vec<_> = w
            .mouth
            .as_ref()
            .unwrap()
            .periods
            .windows(2)
            .filter(|p| p[0].1 != p[1].1)
            .map(|p| measure::frame(p[1].0.to_f64(), bpm, rate))
            .collect();
        assert!(frames.len() >= 3);
        let jumps = measure::jumps(&render(&held), rate, &frames);
        let worst = jumps.iter().copied().fold(f32::MIN, f32::max);
        assert!(
            worst <= 8.0,
            "seed {seed}: the wub jumps {worst} dB at a rate step"
        );
    }
}

/// The bass's mouth over one note held on the key from `from` to the end, on
/// a plain strip: what the mouth alone does.
fn control(s: &Score, w: &Wobble, from: Q) -> Result<Score, crate::pattern::time::Refused> {
    let mut c = Score::new(s.chart.clone());
    let mut w = w.clone();
    let len = s.chart.end.minus(from)?;
    w.notes = vec![crate::pattern::form::Placed {
        at: from,
        len,
        v: crate::pattern::score::Growled {
            pitch: crate::pattern::score::Pitch::new(24 + s.chart.key.rem_euclid(12))?,
            vel: crate::pattern::score::Vel::pct::<90>(),
            glide: None,
            gain: 0.0,
        },
    }];
    w.out = crate::pattern::score::Out::Strip(crate::pattern::score::Strip::plain(
        synth::fx::desk::Track::LOW,
    ));
    c.wobble("control", w)?;
    Ok(c)
}

#[test]
fn bass_sounds_move_on_the_beat() {
    for seed in 0..tower::genre::BASSES.len() as u64 {
        let score = wobble_score(seed);
        let drop = score
            .chart
            .sections
            .iter()
            .find(|s| s.role == crate::pattern::score::Role::Hard)
            .unwrap()
            .span;
        let Part::Wobble(w) = &score.parts()[0].1 else {
            panic!()
        };
        let m = w.mouth.as_ref().unwrap();
        for bar in drop.from().floor()..drop.to().floor() {
            let changes: Vec<_> = m.periods.iter().filter(|(t, _)| t.floor() == bar).collect();
            assert!(changes.windows(2).any(|p| p[0].1 != p[1].1));
            for line in [&w.fold, &w.throat, &w.drive, &m.depth] {
                let points: Vec<_> = line
                    .points()
                    .iter()
                    .filter(|(t, _)| t.floor() == bar)
                    .collect();
                assert!(points.windows(2).any(|p| p[0].1 != p[1].1));
            }
        }
    }
}

#[test]
fn a_slide_and_hat_roll_allocate_nothing_in_the_mixer() {
    use crate::pattern::line::Line;
    use assert_no_alloc::{assert_no_alloc, violation_count};
    let mut page = tower::compact_arrangement();
    let Line::Drums(drums) = &mut page.tracks[0].music else {
        panic!()
    };
    drums[0].v.drum = Drum::Hat;
    drums[0].v.roll = Some(16.);
    let Line::Notes(_, bass) = &mut page.tracks[1].music else {
        panic!()
    };
    bass[0][0].v.intent.glide =
        Some(crate::pattern::score::Glide::new(0., -12., Q::ZERO, Q::BAR).unwrap());
    let (s, reports) = tower::electronic().perform(&page).unwrap();
    assert!(reports.iter().all(|r| r.missed.is_empty()));
    let song = lower(&s).unwrap();
    let a = 0.;
    let frame = |bar| measure::frame(bar, s.chart.bpm.get(), RATE as f32);
    let (mut host, mut engine) = synth::mixer::Host::new(&synth::mixer::Config {
        rate: song.rate(),
        channels: song.channels(),
        ..synth::mixer::Config::default()
    })
    .unwrap();
    host.seek_at(
        &song,
        synth::song::EngineFrame(0),
        synth::song::SongFrame(frame(a) as u64),
    )
    .unwrap();
    let before = violation_count();
    let mut peak = 0.0f32;
    for _ in 0..frame(2.0) / synth::mixer::Q {
        peak = assert_no_alloc(|| {
            engine
                .step()
                .iter()
                .flatten()
                .fold(peak, |p, x| p.max(x.abs()))
        });
    }
    assert!(peak > 0.01);
    assert_eq!(before, violation_count());
}

/// Isolate a swung take already on the hand page. Reuse its first bar,
/// skipping the first snare, so every join tests a possible read-through.
fn swung_deck() -> (Score, Vec<f32>) {
    use crate::pattern::score::{Cuts, Mark, Out, Strip};
    let page = include_str!("../../songs/hand/razor-psalm.vau");
    let (s, _) = crate::vau::score("hand", page, crate::vau::shelf).unwrap();
    let mut tape = s
        .parts()
        .iter()
        .find_map(|(_, p)| match p {
            Part::Tape { tape, .. } if tape.take.marks.iter().any(|m| m.1 == Mark::Snare) => {
                Some((**tape).clone())
            }
            _ => None,
        })
        .unwrap();
    let snare = tape
        .take
        .marks
        .iter()
        .find(|m| m.1 == Mark::Snare)
        .unwrap()
        .0
        .times(16)
        .unwrap()
        .floor() as usize;
    let mut ground: Vec<_> = (0..16).collect();
    ground.swap(snare, snare + 1);
    tape.phrases = (0..12)
        .map(|i| Cuts {
            at: Q::bars(i),
            step: Q::sixteenths(1),
            ground: ground.clone(),
            plays: vec![],
        })
        .collect();
    let mut chart = s.chart;
    chart.end = Q::bars(12);
    chart.desk = tower::plain_desk();
    let mut alone = Score::new(chart);
    alone
        .tape(
            "drums",
            tape,
            Out::Strip(Strip::plain(synth::fx::desk::Track::PLAIN)),
        )
        .unwrap();
    alone.chart.desk.master = dsp::MasterSettings {
        shelf_db: 0.0,
        ratio: 1.0,
        makeup_db: 0.0,
        drive: 0.0,
        ceiling_db: -0.1,
        ..alone.chart.desk.master
    };
    let mono: Vec<f32> = render(&alone)
        .chunks(2)
        .map(|f| 0.5 * (f[0] + f[1]))
        .collect();
    let peak = mono.iter().fold(0.0f32, |p, x| p.max(x.abs()));
    assert!(peak > 0.);
    (alone, mono.iter().map(|x| x / peak).collect())
}

/// A slice that starts late on its swung stroke is shorter than its step:
/// its play must not read on into the drum after it before the step ends.
/// Of plain plays of a slice a millisecond and a half or more short of its
/// step, none bends the wave in the 1.3 to 0.7 ms before its step ends by
/// a fiftieth of the deck's loudest sample. (Unkept, the drum after the
/// slice was begun there, a jump of a third of the loudest sample; what a
/// strip's filters ring on with after a play is shut does not bend.)
#[test]
fn a_swung_slice_does_not_strike_the_next_drum_early() {
    use crate::pattern::lower::{Tapes, lower_seen};
    use crate::pattern::score::Edit;
    let (s, deck) = swung_deck();
    let (rate, bpm) = (RATE as f32, s.chart.bpm.get());
    let (index, tape) = (s.parts().iter().enumerate())
        .find_map(|(i, p)| match &p.1 {
            Part::Tape { tape, .. } if p.0 == "drums" => Some((i, tape)),
            _ => None,
        })
        .unwrap();
    let seen = lower_seen(&s, None, &mut Tapes::default()).unwrap().1;
    let slices = &seen.iter().find(|x| x.part == index).unwrap().slices;
    // (A step of the take's grid on the reel: from one even slice, which
    // starts on its line, to the next.)
    let line = (slices[2].0 - slices[0].0) / 2;
    let ms = |t: f32| (t * rate / 1000.0) as usize;
    let mut read = Vec::new();
    for c in tape
        .phrases
        .iter()
        .filter(|c| (0.0..11.0).contains(&c.at.to_f64()))
    {
        for (k, slice) in c.ground.iter().enumerate() {
            let plain = c.plays.iter().all(|p| {
                !(p.step..p.step + p.steps.max(1)).contains(&(k as u32))
                    || (p.steps <= 1 && p.edits.iter().all(|e| matches!(e, Edit::Velocity(_))))
            });
            let (from, to, _) = slices[*slice];
            if !plain || to - from + 70 > line {
                continue;
            }
            let end = measure::frame(c.at.to_f64() + c.step.to_f64() * (k + 1) as f64, bpm, rate);
            let bend = (end - ms(1.3)..end - ms(0.7))
                .map(|i| (deck[i + 1] - 2.0 * deck[i] + deck[i - 1]).abs())
                .fold(0.0f32, f32::max);
            read.push((c.at.to_f64(), k, bend));
        }
    }
    assert!(read.len() >= 3, "{read:?}");
    assert!(read.iter().all(|(_, _, bend)| *bend < 0.02), "{read:?}");
}

/// Where a chop joins a slice to one that does not follow it on the reel,
/// the play before must not sound the head of the drum that does: of the
/// joins where a plain play would read on into a snare, no more than one
/// in ten clicks.
#[test]
fn a_play_does_not_sound_the_drum_after_its_slice_at_a_join() {
    mod join_click {
        const NEAR_MS: f32 = 3.0;
        const CLICK_FLOOR: f32 = 0.003;
        const CLICK_OVER: f64 = 12.0;
        const STARTS: f64 = 6.0;
        const START_OVER: f64 = 6.0;

        fn db(power: f64) -> f64 {
            10.0 * power.max(1e-12).log10()
        }

        fn level(x: &[f32], from: usize, to: usize) -> f64 {
            let a = from.min(x.len());
            let b = to.min(x.len()).max(a);
            let s = &x[a..b];
            let p = s.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / s.len().max(1) as f64;
            db(p)
        }

        fn quantile(v: &[f64], p: f64) -> f64 {
            let mut s = v.to_vec();
            s.sort_by(f64::total_cmp);
            let i = ((s.len().max(1) - 1) as f64 * p.clamp(0.0, 1.0)).round() as usize;
            s.get(i).copied().unwrap_or(0.0)
        }

        fn bend(x: &[f32], i: usize) -> f32 {
            match (
                i.checked_sub(1).and_then(|j| x.get(j)),
                x.get(i),
                x.get(i + 1),
            ) {
                (Some(a), Some(b), Some(c)) => (c - 2.0 * b + a).abs(),
                _ => 0.0,
            }
        }

        struct Bent {
            at: usize,
            top: f32,
            after: f64,
            before: f64,
        }

        impl Bent {
            fn starts(&self) -> bool {
                self.after - self.before >= STARTS
            }
            fn sharp(&self) -> f64 {
                2.0 * db(f64::from(self.top)) - self.after
            }
        }

        fn bent(x: &[f32], rate: f32, edge: usize) -> Bent {
            let ms = |t: f32| ((t * rate / 1000.0) as usize).max(1);
            let (near, guard, ten) = (ms(NEAR_MS), ms(1.0), ms(10.0));
            let (mut at, mut top) = (edge, 0.0f32);
            for i in edge.saturating_sub(near)..=edge + near {
                let b = bend(x, i);
                if b > top {
                    (at, top) = (i, b);
                }
            }
            Bent {
                at,
                top,
                after: level(x, at + guard, at + guard + ten),
                before: level(x, at.saturating_sub(guard + ten), at.saturating_sub(guard)),
            }
        }

        pub fn starts(x: &[f32], rate: f32, sixteenth: f64, edges: &[usize]) -> Option<f64> {
            let far = (2.0 * NEAR_MS * rate / 1000.0) as usize;
            let mut edges = edges.to_vec();
            edges.sort_unstable();
            let own = |f: usize| {
                let k = edges.partition_point(|e| *e + far < f);
                edges.get(k).is_some_and(|e| e.abs_diff(f) <= far)
            };
            let sharp: Vec<f64> = (0..)
                .map(|k| (f64::from(k) * sixteenth.max(1.0)).round() as usize)
                .take_while(|f| *f < x.len())
                .filter(|f| !own(*f))
                .map(|f| bent(x, rate, f))
                .filter(|b| b.top > 0.0 && b.starts())
                .map(|b| b.sharp())
                .collect();
            (sharp.len() >= 8).then(|| quantile(&sharp, 0.95))
        }

        pub fn click(
            x: &[f32],
            rate: f32,
            edge: usize,
            own: Option<f64>,
        ) -> Option<(usize, f64, f64)> {
            let ms = |t: f32| ((t * rate / 1000.0) as usize).max(1);
            let (reach, guard) = (ms(40.0), ms(1.0));
            let b = bent(x, rate, edge);
            if b.top < CLICK_FLOOR {
                return None;
            }
            let over = if b.starts() {
                b.sharp() - own? - START_OVER + CLICK_OVER
            } else {
                let mut around: Vec<f32> = (b.at.saturating_sub(reach)..=b.at + reach)
                    .filter(|i| i.abs_diff(b.at) > guard)
                    .map(|i| bend(x, i))
                    .collect();
                around.sort_by(f32::total_cmp);
                let most = (around.get(around.len().saturating_sub(1) * 49 / 50))
                    .copied()
                    .unwrap_or(0.0);
                2.0 * (db(f64::from(b.top)) - db(f64::from(most)))
            };
            (over >= CLICK_OVER).then_some((b.at, f64::from(b.top), over))
        }
    }

    use crate::pattern::lower::{Tapes, lower_seen};
    use crate::pattern::score::{Edit, Mark};
    use join_click as rehearse;
    let (s, deck) = swung_deck();
    let (rate, bpm) = (RATE as f32, s.chart.bpm.get());
    let (index, tape) = (s.parts().iter().enumerate())
        .find_map(|(i, p)| match &p.1 {
            Part::Tape { tape, .. } if p.0 == "drums" => Some((i, tape)),
            _ => None,
        })
        .unwrap();
    let seen = lower_seen(&s, None, &mut Tapes::default()).unwrap().1;
    let slices = &seen.iter().find(|x| x.part == index).unwrap().slices;
    let mut joins = Vec::new();
    for c in tape.phrases.iter().filter(|c| c.at.to_f64() < 11.0) {
        let plain = |k: u32| {
            c.plays.iter().all(|p| {
                !(p.step..p.step + p.steps.max(1)).contains(&k)
                    || (p.steps <= 1 && p.edits.iter().all(|e| matches!(e, Edit::Velocity(_))))
            })
        };
        for k in 1..c.ground.len() {
            let (was, now) = (c.ground[k - 1], c.ground[k]);
            let on = slices.get(was + 1).and_then(|s| s.2);
            if plain(k as u32 - 1) && plain(k as u32) && now != was + 1 && on == Some(Mark::Snare) {
                let bar = c.at.to_f64() + c.step.to_f64() * k as f64;
                joins.push(measure::frame(bar, bpm, rate));
            }
        }
    }
    let sixteenth = 15.0 / bpm * f64::from(rate);
    let own = rehearse::starts(&deck, rate, sixteenth, &joins);
    let clicking = (joins.iter())
        .filter(|f| rehearse::click(&deck, rate, **f, own).is_some())
        .count();
    assert!(joins.len() >= 5, "{} joins read", joins.len());
    assert!(
        10 * clicking <= joins.len(),
        "{clicking} of {} joins click",
        joins.len()
    );
}

#[test]
fn each_native_seat_keeps_every_playable_pitch_and_time_without_transposition() {
    use crate::pattern::form::Placed;
    use crate::pattern::line::{Intent, Line, Note};
    use crate::pattern::score::{Struck, Vel};
    use crate::pattern::tower::{Arrangement, Band, Track};
    use synth::instruments::{Kind as Role, node};
    let band = Band::new(node::kit::TR909)
        .guitar(
            Role::Chords,
            "guitar",
            node::Guitar::with(node::guitar::GUITAR.patch),
            1,
        )
        .listed(
            Role::Bass,
            "wobble",
            node::Wobble::new(node::wobble::GROWL),
            Some(node::Wobble::PITCH),
        )
        .listed(Role::Lead, "keys", node::Grand::new(), None)
        .pad(Role::Pad, "pad", node::pad::DARK.pad);
    let plan = audit::baroque_page(301).plan;
    for step in 0..8 {
        let at = Q::sixteenths(step);
        let len = Q::sixteenths(2);
        let vel = Vel::pct::<75>();
        let mut tracks = vec![Track::new(
            "kit",
            Line::Drums(vec![Placed {
                at,
                len,
                v: Struck {
                    drum: Drum::Kick,
                    vel,
                    tune: -1.0,
                    roll: None,
                },
            }]),
        )];
        for (name, role, root) in [
            ("guitar", Role::Chords, 52),
            ("bass", Role::Bass, 36),
            ("keys", Role::Lead, 67),
            ("pad", Role::Pad, 55),
        ] {
            let notes = [0, 2, 5]
                .into_iter()
                .enumerate()
                .map(|(i, offset)| Placed {
                    at: at.plus(Q::sixteenths(2 * i as i64)).unwrap(),
                    len,
                    v: Note {
                        pitch: (root + offset + (step % 5) as i32) as f32,
                        vel,
                        intent: Intent::default(),
                    },
                })
                .collect();
            tracks.push(Track::new(name, Line::pitched(role, notes).unwrap()));
        }
        let arr = Arrangement {
            plan: plan.clone(),
            tracks,
        };
        let (score, reports) = band.perform(&arr).unwrap();
        assert_eq!(score.chart.desk, band.desk);
        assert_eq!(
            (score.clone(), reports.clone()),
            band.perform(&arr).unwrap()
        );
        assert!(
            reports
                .iter()
                .flat_map(|r| &r.voices)
                .all(|v| v.as_ref().is_some_and(|seat| seat.octaves == 0))
        );
        assert_eq!(audit::account(&arr, &score, &reports), (13, 0));
        let Part::Kit(kit) = &score.parts()[0].1 else {
            panic!("missing kit")
        };
        let Line::Drums(written) = &arr.tracks[0].music else {
            panic!("missing drum track")
        };
        assert_eq!(&kit.notes, written);
    }
}

#[test]
fn every_note_is_given_or_reported_even_on_a_single_voice() {
    use synth::instruments::{Kind as Role, node};
    for seed in 1..=6 {
        let arr = audit::metal_page(seed);
        let mut band = crate::pattern::band::Band::new(node::kit::TR909);
        for role in [Role::Chords, Role::Bass, Role::Lead, Role::Pad] {
            band = band.listed(
                role,
                "wobble",
                node::Wobble::new(node::wobble::GROWL),
                Some(node::Wobble::PITCH),
            );
        }
        let (score, reports) = band.perform(&arr).unwrap();
        let (played, missed) = audit::account(&arr, &score, &reports);
        assert!(played > 0 && missed > 0);
    }
}

#[test]
fn held_voices_stay_put_and_released_voices_take_the_next_chord_from_below() {
    use crate::pattern::form::Placed;
    use crate::pattern::line::{Intent, Line, Note};
    use crate::pattern::score::Vel;
    use synth::instruments::Kind;
    let note = |at, length, pitch| Placed {
        at: Q::bars(at),
        len: Q::bars(length),
        v: Note {
            pitch,
            vel: Vel::pct::<90>(),
            intent: Intent::default(),
        },
    };
    let held = note(0, 2, 48.0);
    let high = note(0, 1, 55.0);
    let low = note(1, 1, 40.0);
    let back = note(2, 1, 36.0);
    let source = vec![high.clone(), back.clone(), held.clone(), low.clone()];
    let Line::Notes(_, voices) = Line::pitched(Kind::Chords, source).unwrap() else {
        panic!()
    };
    assert_eq!(voices, vec![vec![held, back], vec![high, low]]);
}

#[test]
fn a_full_seat_spills_whole_voices_before_refusing_any() {
    use crate::pattern::band::{Band, Reason};
    use synth::instruments::{Kind as Role, node};
    let arr = audit::metal_page(1);
    let mut band = Band::new(node::kit::TR909);
    for role in [Role::Chords, Role::Bass, Role::Lead, Role::Pad] {
        band = band.listed(
            role,
            "one",
            node::Wobble::new(node::wobble::GROWL),
            Some(node::Wobble::PITCH),
        );
    }
    let (_, reports) = band.perform(&arr).unwrap();
    let report = reports.iter().find(|p| p.role == Role::Chords).unwrap();
    assert!(report.missed.iter().any(|(_, r)| *r == Reason::NoSeat));
    let band = band.pad(Role::Chords, "upper", node::pad::DARK.pad);
    let (new, reports) = band.perform(&arr).unwrap();
    let report = reports.iter().find(|p| p.role == Role::Chords).unwrap();
    assert!(report.missed.is_empty());
    assert_eq!(report.voices[0].as_ref().unwrap().seat, "one");
    assert!(report.voices.len() > 1);
    assert!(
        report
            .voices
            .iter()
            .skip(1)
            .all(|v| v.as_ref().unwrap().seat == "upper")
    );
    lower(&new).unwrap();
    audit::account(&arr, &new, &reports);
}

#[test]
fn one_seat_can_move_voices_in_opposite_octaves_but_never_split_one() {
    use crate::pattern::band::{Band, Reason};
    use crate::pattern::form::Placed;
    use crate::pattern::line::{Intent, Line, Note};
    use crate::pattern::score::Vel;
    use crate::pattern::tower::{Arrangement, Track};
    use synth::instruments::{Kind as Role, node};
    let notes = [(12.0, 24.0), (115.0, 103.0)].map(|(a, b)| {
        [a, b]
            .into_iter()
            .enumerate()
            .map(|(bar, pitch)| Placed {
                at: Q::bars(bar as i64),
                len: Q::BAR,
                v: Note {
                    pitch,
                    vel: Vel::pct::<75>(),
                    intent: Intent::default(),
                },
            })
            .collect()
    });
    let arr = Arrangement {
        plan: audit::dungeon_page(1).plan,
        tracks: vec![Track::new("pair", Line::Notes(Role::Pad, notes.into()))],
    };
    let empty = Band::new(node::kit::TIGHT);
    let (silent, reports) = empty.perform(&arr).unwrap();
    assert_eq!(audit::account(&arr, &silent, &reports), (0, 4));
    assert_eq!(reports[0].missed.len(), 4);
    assert!(
        reports[0]
            .missed
            .iter()
            .all(|(_, why)| *why == Reason::NoSeat)
    );
    let band = empty.listed(Role::Pad, "keys", node::Grand::new(), None);
    let (score, reports) = band.perform(&arr).unwrap();
    let seats = &reports[0].voices;
    assert_eq!(seats[0].as_ref().unwrap().octaves, 1);
    assert_eq!(seats[1].as_ref().unwrap().octaves, -1);
    assert!(reports[0].missed.is_empty());
    assert_eq!(audit::account(&arr, &score, &reports), (4, 0));
}

/// Every acoustic kit part across thall styles and song numbers is played by one human drummer: one `Part::Kit` (so
/// The acoustic kit holds to the drummer's physical limits.
#[test]
fn acoustic_kit_is_played_by_a_body() {
    use crate::pattern::body::{Clock, Drummer, Stroke as BodyStroke};
    use std::collections::{BTreeMap, BTreeSet};
    use synth::instruments::node::{Kit, KitAir};

    let style = "black metal";
    for seed in 1..=20 {
        let write = || {
            tower::electric()
                .perform(&audit::metal_page(seed))
                .unwrap()
                .0
        };
        let score = write();
        assert_eq!(score, write());
        let kits: Vec<_> = score
            .parts()
            .iter()
            .filter_map(|(_, p)| match p {
                Part::Kit(k) => Some(k.as_ref()),
                _ => None,
            })
            .collect();
        assert_eq!(
            kits.len(),
            1,
            "{style:?} seed {seed}: expected one acoustic kit"
        );
        let kit = kits[0];
        assert!(
            KitAir::of(&Kit::new(kit.preset)).shares(),
            "{style:?} seed {seed}: acoustic preset must share air"
        );
        assert!(!kit.notes.is_empty(), "{style:?} seed {seed}: empty kit");

        // Every note stays inside [0, end) and carries human micro-timing.
        let mut off_grid = 0usize;
        let mut by_drum: BTreeMap<u8, BTreeSet<i32>> = BTreeMap::new();
        let mut strokes = Vec::with_capacity(kit.notes.len());
        for n in &kit.notes {
            assert!(
                n.at >= Q::ZERO && n.at < score.chart.end,
                "{style:?} seed {seed}: stroke out of bounds at {:?}",
                n.at
            );
            let f16 = n.at.to_f64() * 16.0;
            if (f16 - f16.round()).abs() > 1e-4 {
                off_grid += 1;
            }
            by_drum
                .entry(n.v.drum as u8)
                .or_default()
                .insert((n.v.vel.get() * 10_000.0).round() as i32);
            strokes.push(BodyStroke {
                step: f16.round() as i64,
                piece: n.v.drum,
                loud: f64::from(n.v.vel.get()),
                late: ((f16 - f16.round()) * 8.).round() as i64,
            });
        }
        assert!(
            off_grid > 0,
            "{style:?} seed {seed}: acoustic kit strokes are rigidly quantized"
        );
        for (drum, vels) in &by_drum {
            let count = kit.notes.iter().filter(|n| n.v.drum as u8 == *drum).count();
            if count >= 6 {
                assert!(
                    vels.len() > 1,
                    "{style:?} seed {seed}: drum {drum} has flat velocity across {count} hits"
                );
            }
        }

        let drummer = Drummer {
            double: true,
            gravity: true,
            ..Drummer::new(seed)
        }
        .plain();
        let perf = drummer.perform(&strokes, Clock::straight(score.chart.bpm.get()));
        assert!(
            perf.dropped.is_empty(),
            "{style:?} seed {seed} ({} bpm): dropped {} strokes: {:?}",
            score.chart.bpm.get(),
            perf.dropped.len(),
            perf.dropped.first()
        );
        let faults = perf.audit(&drummer);
        assert_eq!(
            faults.total(),
            0,
            "{style:?} seed {seed}: body audit faults {faults:?}"
        );
    }
}

/// Acoustic `Part::Kit` parts lower through `KitAir` (so a lone kick excites
/// sympathetic snare-wire buzz on the snare strip), while drum-machine kits
/// (`TR808`/`TR909` in dubstep and trap) lower without `KitAir` and stay dry.
#[test]
fn acoustic_kit_parts_stand_in_kit_air_and_machines_do_not() {
    use crate::pattern::form::{Line, Placed};
    use crate::pattern::score::{
        Bpm, Chart, Desk, GroupStrip, Kit as ScoreKit, KitStrips, Struck, Vel,
    };
    use dsp::MasterSettings;
    use std::any::TypeId;
    use synth::fx::desk::{Space, Track};
    use synth::instruments::node::{KitAir, kit};

    let air_nodes = |song: &synth::song::Song| -> usize {
        song.graph()
            .nodes
            .iter()
            .filter(|n| n.ident.kind == TypeId::of::<KitAir>())
            .count()
    };

    // and snare strip open (0 dB, no room) must excite sympathetic snare-wire
    // energy on acoustic presets (TIGHT, STAGE) and stay orders of magnitude
    // quieter on drum-machine presets (TR909, TR808).
    let lone_kick_snare_peak = |preset: kit::KitPreset| -> f32 {
        let chart = Chart {
            bpm: Bpm::whole(120).unwrap(),
            end: Q::BAR,
            key: 40,
            sections: Vec::new(),
            desk: Desk {
                master: MasterSettings::BAND,
                space: Space {
                    decay: 1.0,
                    size: 1.0,
                    damp: 0.5,
                    predelay: 0.01,
                    echo: 0.25,
                    feedback: 0.0,
                    echo_low: 400.0,
                },
                stage: None,
                room_low_cut: None,
                echo_return: Line::new(),
                room_return: Line::new(),
                room_decay: Line::new(),
                level: Line::new(),
            },
        };
        let mut score: Score = Score::new(chart);
        let muted = GroupStrip::plain(Track {
            level: -90.0,
            ..Track::PLAIN
        });
        let open = GroupStrip::plain(Track::PLAIN);
        score
            .kit(
                "kit",
                ScoreKit {
                    preset,
                    notes: vec![Placed {
                        at: Q::ZERO,
                        len: Q::sixteenths(1),
                        v: Struck {
                            drum: Drum::Kick,
                            vel: Vel::new(1.0).unwrap(),
                            tune: 0.0,
                            roll: None,
                        },
                    }],
                    groups: KitStrips {
                        kick: muted.clone(),
                        snare: open,
                        hats: muted.clone(),
                        toms: muted.clone(),
                        cymbals: muted.clone(),
                        hands: muted,
                    },
                },
            )
            .unwrap();
        assert_eq!(
            air_nodes(&lower(&score).unwrap()),
            usize::from(KitAir::of(&synth::instruments::node::Kit::new(preset)).shares())
        );
        let audio = measure::render(&score, 0.0).unwrap();
        audio.iter().fold(0.0f32, |m, &x| m.max(x.abs()))
    };

    let tight = lone_kick_snare_peak(kit::TIGHT);
    let stage = lone_kick_snare_peak(kit::STAGE);
    let tr909 = lone_kick_snare_peak(kit::TR909);
    let tr808 = lone_kick_snare_peak(kit::TR808);
    assert!(
        tight > 5e-4 && stage > 5e-4,
        "acoustic kits should excite snare wires on a lone kick: tight={tight}, stage={stage}"
    );
    assert!(
        tight > tr909 * 10.0 && stage > tr808 * 10.0,
        "machine kits must not share snare-wire buzz: tight={tight}, stage={stage}, 909={tr909}, 808={tr808}"
    );
}

/// The remaining game composers make full-length arrangements for all six chairs.
#[test]
fn door_composers_are_full_length_six_role_and_develop() {
    fn check(name: &str, s_mid: &Score, s_other: &Score) {
        let mid = s_mid.chart.end.to_f64() * 240.0 / s_mid.chart.bpm.get();
        assert!(
            (mid / 170.0 - 1.0).abs() <= 0.06,
            "{name} length off: {mid:.1}s"
        );

        let played: Vec<_> = s_mid
            .parts()
            .iter()
            .map(|(name, part)| (*name, audit::events(part)))
            .collect();
        let active_tracks = played
            .iter()
            .filter(|(_, notes)| {
                notes
                    .iter()
                    .any(|(_, _, event)| !matches!(event, audit::Heard::Sweep(..)))
            })
            .count();
        assert_eq!(active_tracks, 6, "{name}: expected six active tracks");
        for role in ["kit", "bass", "chords", "lead", "pad", "colour"] {
            assert!(
                played
                    .iter()
                    .any(|(track, notes)| *track == role && !notes.is_empty()),
                "{name}: missing {role}"
            );
        }

        let hard: Vec<_> = s_mid
            .chart
            .sections
            .iter()
            .filter(|sec| sec.role == crate::pattern::score::Role::Hard)
            .collect();
        assert!(hard.len() >= 2, "{name}: expected >= 2 hard sections");
        let first_bar = hard[0].span.from().floor();
        let last_bar = hard[hard.len() - 1].span.from().floor();
        let window_sig = |bar: i64| {
            played
                .iter()
                .map(|(_, events)| {
                    let mut events = events
                        .iter()
                        .filter(|(at, _, event)| {
                            (bar..bar + 4).contains(&at.floor())
                                && !matches!(event, audit::Heard::Sweep(..))
                        })
                        .map(|(at, _, event)| (at.minus(Q::bars(bar)).unwrap(), *event))
                        .collect::<Vec<_>>();
                    events.sort_unstable();
                    events
                })
                .collect::<Vec<_>>()
        };
        assert_ne!(
            window_sig(first_bar),
            window_sig(last_bar),
            "{name}: returning hard section repeated first hard section verbatim"
        );
        assert_ne!(
            s_mid, s_other,
            "{name}: distinct seeds produced identical scores"
        );
    }
    for spec in tower::catalog::ALL_GENRES {
        let play = |seed| {
            tower::compose::perform(spec, &tower::electric(), seed, None)
                .unwrap()
                .0
        };
        check(spec.name, &play(1), &play(2));
    }
}
