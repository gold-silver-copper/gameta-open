//! The laws: few, and none a snapshot. Bounds hold over several seeds; a
//! seed's own output is compared only with itself in the same run.

mod measure;

use crate::pattern::breakcore::breakcore;
use crate::pattern::lower::{RATE, lower};
use crate::pattern::pat::{Pat, every, onsets, seq, shift};
use crate::pattern::score::{Part, Score, Wobble};
use crate::pattern::time::{Q, Span};
use crate::pattern::tower::catalog::THALL;
use crate::pattern::tower::styles::genre_entry;
use crate::pattern::{Genre, write};
use synth::instruments::node::kit::Drum;

fn render(score: &Score) -> Vec<f32> {
    measure::render(score, 1.0).unwrap()
}

fn span_of(s: &Score, name: &str) -> Option<(f64, f64)> {
    s.chart
        .sections
        .iter()
        .find(|x| x.name == name)
        .map(|x| (x.span.from().to_f64(), x.span.to().to_f64()))
}

/// The query law: the onsets over a span are the onsets over its parts.
#[test]
fn a_query_splits_and_joins() {
    let p: Pat<u8> = Pat::Stack(vec![
        every(16, 3, 5, 1),
        shift(
            Q::ratio::<1, 3>(),
            seq(vec![Pat::Pure(2), Pat::Silence, Pat::Pure(3)]),
        ),
        shift(Q::ratio::<3, 7>(), every(8, 1, 3, 4)),
    ]);
    let at = |a: Q, b: Q| -> Vec<(Q, u8)> {
        let mut v: Vec<(Q, u8)> = onsets(&p, Span::new(a, b).unwrap())
            .unwrap()
            .into_iter()
            .map(|e| (e.part.from(), e.v))
            .collect();
        v.sort_by(|x, y| x.0.cmp(&y.0).then(x.1.cmp(&y.1)));
        v
    };
    let mid = Q::ratio::<17, 7>();
    let mut halves = at(Q::ZERO, mid);
    halves.extend(at(mid, Q::bars(5)));
    let whole = at(Q::ZERO, Q::bars(5));
    assert!(!whole.is_empty());
    assert_eq!(whole, halves);
}

/// Determinism: one song written twice is the same score, and sounds the
/// same to the sample.
#[test]
fn one_song_twice_is_the_same() {
    assert_eq!(Genre::named("metal"), Some(Genre::Thall));
    let t = write(Genre::Thall, 3).unwrap();
    assert_eq!(t, write(Genre::Thall, 3).unwrap());
    let d = write(Genre::Dubstep, 3).unwrap();
    assert_eq!(d, write(Genre::Dubstep, 3).unwrap());
    assert!(render(&d) == render(&d), "dubstep renders differ");
    let b = breakcore(3, None).unwrap();
    assert_eq!(b, breakcore(3, None).unwrap());
}

/// The seeded writers and their lowering agree on playable songs.
#[test]
fn seeded_songs_lower() {
    for seed in 1..=12 {
        for (genre, score) in [
            ("thall", write(Genre::Thall, seed)),
            ("dubstep", write(Genre::Dubstep, seed)),
            ("trap", write(Genre::Trap, seed)),
        ] {
            lower(&score.unwrap()).unwrap_or_else(|e| panic!("{genre} {seed}: {e}"));
        }
    }
    for seed in 1..=6 {
        lower(&breakcore(seed, None).unwrap()).unwrap_or_else(|e| panic!("breakcore {seed}: {e}"));
    }
}

/// Every take can be played by its players: no world writes a note off an
/// instrument's compass into a take (set up, not recorded, so every world
/// is asked over many seeds). (Mashcore's organ chords, each voice led to
/// the nearest tone, walked down under the organ's lowest key over a
/// falling progression: its seed 25 was refused when lowered.)
#[test]
fn every_worlds_takes_can_be_played() {
    use crate::pattern::breakcore::World;
    for world in World::ALL {
        for seed in 0..4u64 {
            let score = breakcore(seed, Some(world)).unwrap();
            let seconds = score.chart.end.to_f64() * 240.0 / score.chart.bpm.get();
            assert!(
                (145.0..=250.0).contains(&seconds),
                "{world:?} {seed}: {seconds:.1}s"
            );
            if let Err(e) = crate::pattern::lower::takes_play(&score) {
                panic!("{world:?} seed {seed}: {e}");
            }
        }
    }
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
        let s = breakcore(seed, None).unwrap();
        law("breakcore", seed, &s.chart.sections);
        let s = write(Genre::Dubstep, seed).unwrap();
        law("dubstep", seed, &s.chart.sections);
        let s = write(Genre::Thall, seed).unwrap();
        law("thall", seed, &s.chart.sections);
        let s = write(Genre::Trap, seed).unwrap();
        law("trap", seed, &s.chart.sections);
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
    let differ = |a: [String; 4], b: [String; 4]| a.iter().zip(&b).filter(|(x, y)| x != y).count();
    for seed in 1..=10u64 {
        let (a, b) = (
            write(Genre::Thall, seed).unwrap(),
            write(Genre::Thall, seed + 100).unwrap(),
        );
        assert!(
            differ(identity(&a, 116.0), identity(&b, 116.0)) >= 2,
            "thall {seed}"
        );
        let (a, b) = (
            write(Genre::Dubstep, seed).unwrap(),
            write(Genre::Dubstep, seed + 100).unwrap(),
        );
        assert!(
            differ(identity(&a, 144.0), identity(&b, 144.0)) >= 2,
            "dubstep {seed}"
        );
    }
}

/// Inside a run the hand comes back up more softly. Even with the whole
/// band playing, a gated breakdown must not turn into a wall of sound.
#[test]
fn thall_accents_the_first_stroke_and_breaks_up_the_slam() {
    let rate = RATE as f32;
    for seed in 1..=2u64 {
        let s = THALL.score(seed).unwrap();
        let (_, Part::Guitars(g)) = s.parts().iter().find(|p| p.0 == "chords").unwrap() else {
            panic!("missing rhythm player")
        };
        let mut head = 0.0;
        let mut next = None;
        let mut follows = 0;
        for n in g.notes.iter().filter(|n| n.len < Q::sixteenths(1)) {
            let first = s.chart.sections.iter().any(|sec| sec.span.from() == n.at);
            if !first && next == Some(n.at) {
                follows += 1;
                assert!(
                    n.v.vel.get() < head,
                    "seed {seed} at {:?}: upstroke louder than its head",
                    n.at
                );
                assert_eq!(n.v.touch, dsp::Touch::Up);
            } else {
                head = n.v.vel.get();
                assert_eq!(n.v.touch, dsp::Touch::Picked);
            }
            next = Some(n.at.plus(Q::sixteenths(1)).unwrap());
        }
        assert!(follows > 0, "seed {seed}: no accented run");
        let audio = render(&s);
        let bpm = s.chart.bpm.get();
        for sec in &s.chart.sections {
            let w = (sec.span.from().to_f64(), sec.span.to().to_f64());
            if matches!(sec.name, "breakdown" | "slam") {
                let v = measure::levels(&audio, rate, bpm, w, 32, None);
                let range = measure::percentile(&v, 0.95) - measure::percentile(&v, 0.1);
                assert!(
                    range >= 10.0,
                    "seed {seed}: the breakdown is a wall ({range} dB)"
                );
            }
        }
    }
}

/// Hear the actual driven guitar and clean bass together through their bus
/// and room. The contrast belongs to the pair: a cymbal can ring across a rest.
/// Sixteenth-level spread and range are floors, not targets for the compressor.
#[test]
fn thall_low_pair_goes_quiet_between_strokes() {
    use crate::pattern::tower::compose;
    use synth::instruments::Kind;
    let rate = RATE as f32;
    let mut songs = Vec::new();
    for seed in 1..=3 {
        let mut page = compose::compose(&THALL, seed, None).unwrap();
        page.tracks
            .retain(|t| matches!(t.role, Kind::Bass | Kind::Chords));
        let band = THALL.band.build_for(&page.plan, seed);
        let (pair, _) = band.perform(&page).unwrap();
        assert_eq!(pair.parts().len(), 2);
        assert_eq!(pair.buses().len(), 1);
        let audio = render(&pair);
        let bpm = pair.chart.bpm.get();
        let mut riffs = Vec::new();
        for sec in pair.chart.sections.iter().filter(|x| x.name == "riff") {
            let w = (sec.span.from().to_f64(), sec.span.to().to_f64());
            let range = measure::range(&audio, rate, bpm, w);
            let spread = measure::spread(&audio, rate, bpm, w);
            let rests = measure::rests(&audio, rate, bpm, w);
            riffs.push([spread, range, rests]);
        }
        songs.push(median_contrast(&riffs));
    }
    // Three dB below the old pair's medians, not a ceiling on improvement.
    let [spread, range, rests] = median_contrast(&songs);
    assert!(
        spread >= 10.056 && range >= 28.237 && rests <= -25.0,
        "{songs:?}"
    );
}

fn median_contrast(riffs: &[[f32; 3]]) -> [f32; 3] {
    assert!(!riffs.is_empty());
    std::array::from_fn(|i| {
        let mut values: Vec<_> = riffs.iter().map(|r| r[i]).collect();
        values.sort_by(f32::total_cmp);
        (values[(values.len() - 1) / 2] + values[values.len() / 2]) * 0.5
    })
}

/// Listen inside written rests, not just to a distribution of quiet frames.
/// A released string can still ring; closing the pair cuts it before the room.
#[test]
fn dry_low_pair_closes_inside_the_written_rests() {
    use crate::pattern::tower::compose;
    use synth::instruments::Kind;
    let mut page = compose::compose(&THALL, 1, None).unwrap();
    page.tracks
        .retain(|t| matches!(t.role, Kind::Bass | Kind::Chords));
    let mut band = THALL.band.build_for(&page.plan, 1);
    band.low_pair.as_mut().unwrap().strip.room = None;
    let (pair, _) = band.perform(&page).unwrap();
    let audio = render(&pair);
    let (_, Part::Guitars(g)) = pair.parts().iter().find(|p| p.0 == "chords").unwrap() else {
        panic!()
    };
    let frame = |q: Q| 2 * measure::frame(q.to_f64(), pair.chart.bpm.get(), RATE as f32);
    let mut checked = 0;
    for notes in g.notes.windows(2) {
        let end = notes[0].at.plus(notes[0].len).unwrap();
        let next = notes[1].at;
        if next.minus(end).unwrap() < Q::sixteenths(2) {
            continue;
        }
        let from = frame(end.plus(Q::ratio::<1, 32>()).unwrap());
        let to = frame(next.minus(Q::ratio::<1, 32>()).unwrap());
        let peak = audio[from..to].iter().map(|x| x.abs()).fold(0.0, f32::max);
        assert!(peak < 0.001, "guitar tail {peak} in {end:?}..{next:?}");
        checked += 1;
    }
    assert!(checked > 0);
}

/// Compare adjacent eight-bar windows on the bar grid, ignoring absolute time.
#[test]
fn dubstep_returns_and_develops() {
    for seed in 1..=6 {
        let s = write(Genre::Dubstep, seed).unwrap();
        assert_eq!(s, write(Genre::Dubstep, seed).unwrap());
        let actual = s.chart.end.to_f64() * 240.0 / s.chart.bpm.get();
        assert!((actual / 170.0 - 1.0).abs() <= 0.04, "{actual}s");
        let drops: Vec<_> = s
            .chart
            .sections
            .iter()
            .filter(|m| m.name == "drop")
            .collect();
        assert_eq!(drops.len(), 2);
        let w = s
            .parts()
            .iter()
            .find_map(|(_, p)| match p {
                Part::Wobble(w) => Some(w),
                _ => None,
            })
            .unwrap();
        let phrase = |bar| {
            w.notes
                .iter()
                .filter(|n| (bar..bar + 8).contains(&n.at.floor()))
                .map(|n| (n.at.minus(Q::bars(bar)).unwrap(), n.len, &n.v))
                .collect::<Vec<_>>()
        };
        let mut previous = None;
        for d in drops {
            let a = d.span.from().floor();
            let b = d.span.to().floor();
            assert!(b - a >= 8);
            let head = phrase(a);
            assert!(!head.is_empty());
            assert_ne!(previous.as_ref(), Some(&head));
            previous = Some(head);
            for bar in a..=b - 16 {
                assert_ne!(phrase(bar), phrase(bar + 8), "seed {seed}, bar {bar}");
            }
        }
    }
}

/// The dubstep build arrives: whatever its length, its last half bar has
/// the fastest wub (a sixteenth), its rates only quicken; in the gap nothing
/// is struck but the one snare thrown into the echo at its start, and every
/// other part's strip is silent through it (its release too).
#[test]
fn the_build_arrives_and_the_gap_is_held() {
    for seed in 1..=16u64 {
        let s = write(Genre::Dubstep, seed).unwrap();
        let gaps: Vec<_> = s
            .chart
            .sections
            .windows(3)
            .filter(|rows| rows[1].name == "gap")
            .collect();
        assert_eq!(gaps.len(), 2);
        for rows in gaps {
            assert_eq!((rows[0].name, rows[2].name), ("build", "drop"));
            let (build, gap) = (rows[0].span, rows[1].span);
            let last = build.to().minus(Q::ratio::<1, 2>()).unwrap();
            let sounds = |at: Q, len: Q| at < gap.to() && at.plus(len).unwrap() > gap.from();
            for (name, p) in s.parts() {
                match p {
                    Part::Wobble(w) => {
                        assert!(
                            w.notes.iter().all(|n| !sounds(n.at, n.len)),
                            "seed {seed}: {name} in the gap"
                        );
                        assert!(
                            silent_through(&w.out, gap),
                            "seed {seed}: {name}'s strip sounds in the gap"
                        );
                        let m = w.mouth.as_ref().unwrap();
                        let in_build: Vec<Q> = m
                            .periods
                            .iter()
                            .filter(|(t, _)| build.holds(*t))
                            .map(|x| x.1)
                            .collect();
                        assert!(
                            in_build.windows(2).all(|w| w[1] <= w[0]),
                            "seed {seed}: the wub slows in the build"
                        );
                        let at_last = m.periods.iter().rev().find(|(t, _)| *t <= last).unwrap();
                        assert_eq!(*at_last, (last, Q::ratio::<1, 16>()), "seed {seed}");
                    }
                    Part::Kit(k) => {
                        let inside: Vec<_> =
                            k.notes.iter().filter(|n| sounds(n.at, n.len)).collect();
                        assert_eq!(inside.len(), 1, "seed {seed}: {inside:?}");
                        assert_eq!((inside[0].at, inside[0].v.drum), (gap.from(), Drum::Snare));
                        assert!(k.groups.snare.rides.iter().any(|(send, ride)| matches!(
                            send,
                            synth::fx::desk::Bus::Echo
                        )
                            && ride.points().contains(&(gap.from(), 0.0))));
                    }
                    Part::Pads(x) => {
                        assert!(
                            x.notes.iter().all(|n| !sounds(n.at, n.len)),
                            "seed {seed}: {name} in the gap"
                        );
                        assert!(
                            silent_through(&x.out, gap),
                            "seed {seed}: {name}'s strip sounds in the gap"
                        );
                    }
                    Part::Guitars(g) => {
                        assert!(
                            g.notes.iter().all(|n| !sounds(n.at, n.len)),
                            "seed {seed}: {name} in the gap"
                        );
                    }
                    Part::Voiced { voice, out } => {
                        assert!(
                            voice
                                .placed()
                                .into_iter()
                                .all(|(at, len, _)| !sounds(at, len)),
                            "seed {seed}: {name} in the gap"
                        );
                        assert!(
                            silent_through(out, gap),
                            "seed {seed}: {name}'s strip sounds in the gap"
                        );
                    }
                    Part::Tape { .. } => {
                        panic!("seed {seed}: {name}, a part this law does not judge")
                    }
                }
            }
        }
    }
}

/// Whether a part's strip is declared silent over all of `span`.
fn silent_through(o: &crate::pattern::score::Out, span: Span) -> bool {
    match o {
        crate::pattern::score::Out::Strip(st) => st
            .silent
            .iter()
            .any(|x| x.from() <= span.from() && x.to() >= span.to()),
        crate::pattern::score::Out::Bus { .. } => false,
    }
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
        let s = write(Genre::Dubstep, seed).unwrap();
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

/// The drop lands: at least as loud as the build's climax (its last half
/// bar) and above the build as a whole. The wub's mouth does not jump: the
/// bass's own mouth over one held note (a control: every rate change judged,
/// in the build and in the drop) rises no more than 8 dB in its mids at any
/// step.
#[test]
fn the_drop_lands_and_the_wub_does_not_jump() {
    let rate = RATE as f32;
    for seed in 1..=2u64 {
        let s = write(Genre::Dubstep, seed).unwrap();
        let bpm = s.chart.bpm.get();
        let audio = render(&s);
        let (b, d) = (span_of(&s, "build").unwrap(), span_of(&s, "drop").unwrap());
        let climax = (b.1 - 0.5, b.1);
        let (lb, lc, ld) = (
            measure::loudness(&audio, rate, bpm, b),
            measure::loudness(&audio, rate, bpm, climax),
            measure::loudness(&audio, rate, bpm, d),
        );
        assert!(
            ld >= lc,
            "seed {seed}: the build's climax {lc} over the drop {ld}"
        );
        assert!(
            ld >= lb + 0.5,
            "seed {seed}: the build {lb} not under the drop {ld}"
        );
        let quiet = span_of(&s, "breakdown").unwrap();
        let last = s
            .chart
            .sections
            .iter()
            .rev()
            .find(|m| m.name == "drop")
            .unwrap();
        let last = (last.span.from().to_f64(), last.span.to().to_f64());
        assert!(d.1 <= quiet.0 && quiet.1 <= last.0);
        let finale = measure::loudness(&audio, rate, bpm, last);
        for air in [span_of(&s, "intro").unwrap(), quiet] {
            let soft = measure::loudness(&audio, rate, bpm, air);
            assert!(
                ld.min(finale) >= soft + 2.0,
                "seed {seed}: {ld} {soft} {finale}"
            );
        }
        // (The breath: the gap's last sixteenth, the throw's echoes and the
        // room gone, as the etude's.)
        let g = span_of(&s, "gap").unwrap();
        let breath = *measure::sixteenths(&audio, rate, bpm, g, None)
            .last()
            .unwrap();
        assert!(
            breath <= -60.0,
            "seed {seed}: the gap's last sixteenth at {breath:.1} dB"
        );
        let i = s.parts().iter().position(|(n, _)| *n == "bass").unwrap();
        let Some((_, Part::Wobble(w))) = s.parts().get(i) else {
            panic!("no bass")
        };
        let held = control(&s, w, Q::bars(b.0 as i64)).unwrap();
        let steps: Vec<(f64, usize)> = w
            .mouth
            .as_ref()
            .unwrap()
            .periods
            .windows(2)
            .filter(|p| p[0].1 != p[1].1 && p[1].0.to_f64() >= b.0)
            .map(|p| (p[1].0.to_f64(), measure::frame(p[1].0.to_f64(), bpm, rate)))
            .collect();
        let in_drop = steps.iter().filter(|(t, _)| *t >= d.0).count();
        assert!(
            in_drop >= 3,
            "seed {seed}: {in_drop} rate steps in the drop to judge"
        );
        let frames: Vec<usize> = steps.iter().map(|x| x.1).collect();
        let jumps = measure::jumps(&render(&held), rate, &frames);
        let worst = jumps.iter().copied().fold(f32::MIN, f32::max);
        println!(
            "dubstep {seed}: build {lb:.1} climax {lc:.1} drop {ld:.1} breath {breath:.1}, worst rise {worst:.1} dB of {} ({in_drop} in the drop)",
            jumps.len()
        );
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

/// Breakcore is a song: two and a half to four minutes; each break heard
/// no more than 7 semitones over the tempo it was performed at, nor 2
/// under (a half-time or a blast is played near its own); every bar of the
/// sections the breaks fight in and of the mislead (the whole band)
/// sounding, the tease's second half too (no empty opening); under the
/// master's ceiling and finite throughout.
#[test]
fn a_breakcore_song_is_a_song_1() {
    breakcore_is_a_song(1);
}

#[test]
fn a_breakcore_song_is_a_song_2() {
    breakcore_is_a_song(2);
}

fn breakcore_is_a_song(seed: u64) {
    let rate = RATE as f32;
    {
        let s = breakcore(seed, None).unwrap();
        let cuts = cuts_on_the_lane(&s);
        let bpm = s.chart.bpm.get();
        let seconds = s.chart.end.to_f64() * 240.0 / bpm;
        assert!(
            (150.0..=245.0).contains(&seconds),
            "seed {seed}: {seconds:.0} s"
        );
        for (name, p) in s.parts() {
            if let (true, Part::Tape { tape, .. }) = (name.ends_with("break"), p) {
                let up = match tape.fit {
                    crate::pattern::score::Fit::Record => 12.0 * (bpm / tape.take.bpm.get()).log2(),
                    crate::pattern::score::Fit::Hybrid { semis } => f64::from(semis),
                };
                assert!((-2.0..=7.0).contains(&up), "seed {seed}: {name} {up:.2} up");
            }
        }
        let audio = render(&s);
        assert!(
            audio.iter().all(|x| x.is_finite()),
            "seed {seed}: not finite"
        );
        // What sounds inside a cut: the whole mix, a 64th of a bar at a
        // time after the parts' own release edges (its first 32nd of a
        // bar: 47 ms at the slowest tempo), is under -30 dBFS: no part plays
        // through the hole. (Set after measuring: room tails left in cuts
        // read -35 to -45; the window was widened from a 64th when a
        // slower world's 64th fell inside the edges, each part there at
        // -31 to -37 and gone under -55 by the next.)
        for c in &cuts {
            let (a, b) = (c.from().to_f64(), c.to().to_f64());
            let inside = measure::levels(&audio, rate, bpm, (a, b), 64, None);
            let most = inside.iter().skip(2).copied().fold(f32::MIN, f32::max);
            assert!(
                most <= -30.0,
                "seed {seed}: {most:.1} dBFS sounds in the cut at bar {a:.3}"
            );
        }
        let peak = 20.0 * dsp::measure::true_peak(&audio).max(1e-9).log10();
        assert!(peak <= -0.5, "seed {seed}: true peak {peak:.1} dBTP");
        for sec in &s.chart.sections {
            let (a, b) = (sec.span.from().to_f64(), sec.span.to().to_f64());
            let from = match sec.name {
                "drop" | "switch" | "assault" | "finale" | "mislead" => a,
                "tease" => (a + b) / 2.0,
                _ => continue,
            };
            let mut bar = from;
            while bar < b {
                let l = measure::loudness(&audio, rate, bpm, (bar, bar + 1.0));
                assert!(
                    l > -30.0,
                    "seed {seed}: {} bar {bar} at {l:.1} LUFS",
                    sec.name
                );
                bar += 1.0;
            }
        }
    }
}

/// Every cut on the published lane, a handover's in a section's last bar
/// too (a riser rising through one was a scream where the hole should be).
fn cuts_on_the_lane(s: &Score) -> Vec<Span> {
    (s.moves().iter())
        .filter(|c| c.what == crate::pattern::lane::Gesture::Cut)
        .map(|c| c.span)
        .collect()
}

/// The band answers a tape stop: in the hard sections, where a break's tape
/// stops the sub dives an octave from the stop's start and the kick's strip
/// is silent through it (what sounds in a cut is the song law's).
#[test]
fn the_band_answers_a_stop() {
    use crate::pattern::score::{Edit, Out, Voiced};
    use synth::instruments::node::Gabber;
    use synth::instruments::node::band::Band;
    let mut answered = 0;
    for seed in 1..=8u64 {
        let s = breakcore(seed, None).unwrap();
        let hard: Vec<Span> = (s.chart.sections.iter())
            .filter(|x| matches!(x.name, "drop" | "switch" | "assault" | "finale"))
            .map(|x| x.span)
            .collect();
        let mut stops = Vec::new();
        let (mut kick, mut sub) = (None, None);
        for (name, p) in s.parts() {
            match p {
                Part::Tape { tape, .. } if name.ends_with("break") => {
                    for c in (tape.phrases.iter()).filter(|c| hard.iter().any(|h| h.holds(c.at))) {
                        for pl in &c.plays {
                            let at =
                                |k: u32| c.at.plus(c.step.times(i64::from(k)).unwrap()).unwrap();
                            if pl.edits.iter().any(|e| matches!(e, Edit::Brake(_))) {
                                stops.push(Span::new(at(pl.step), at(pl.step + pl.steps)).unwrap());
                            }
                        }
                    }
                }
                Part::Voiced { voice, out } => {
                    if voice.any().downcast_ref::<Voiced<Gabber>>().is_some() {
                        kick = Some(out.clone());
                    }
                    if let Some(b) = voice.any().downcast_ref::<Voiced<Band>>() {
                        sub = Some(b.clone());
                    }
                }
                _ => {}
            }
        }
        let (Some(Out::Strip(kick)), Some(sub)) = (kick, sub) else {
            panic!("seed {seed}: no kick strip or sub");
        };
        for st in &stops {
            let dives = (sub.notes.iter())
                .any(|n| n.at == st.from() && n.v.glide.is_some_and(|g| g.to() == -12.0));
            assert!(
                dives,
                "seed {seed}: the sub does not dive at {:?}",
                st.from()
            );
            let silent = (kick.silent.iter()).any(|x| x.from() <= st.from() && x.to() >= st.to());
            assert!(
                silent,
                "seed {seed}: the kick sounds through a stop at {:?}",
                st.from()
            );
            answered += 1;
        }
    }
    assert!(answered > 0, "no stop in eight songs");
}

/// Every arrival is set up: a riser reaches each section the breaks fight
/// in, ending within the two bars before it starts.
#[test]
fn every_arrival_is_set_up() {
    use crate::pattern::score::Voiced;
    use synth::instruments::node::Riser;
    for seed in 1..=12u64 {
        let s = breakcore(seed, None).unwrap();
        let riser = (s.parts().iter())
            .find_map(|(_, p)| match p {
                Part::Voiced { voice, .. } => voice.any().downcast_ref::<Voiced<Riser>>(),
                _ => None,
            })
            .unwrap();
        let ends: Vec<Q> = (riser.notes.iter())
            .map(|n| n.at.plus(n.len).unwrap())
            .collect();
        for sec in &s.chart.sections {
            if !matches!(sec.name, "drop" | "switch" | "assault" | "finale") {
                continue;
            }
            let a = sec.span.from();
            let near = ends
                .iter()
                .any(|e| *e <= a && *e >= a.minus(Q::bars(2)).unwrap());
            assert!(near, "seed {seed}: {} at {a:?} not set up", sec.name);
        }
    }
}

/// A held move sounds through its whole span: on the break decks alone,
/// every reverse sounds after its first sixteenth, every tape stop through
/// its first half (its second half is the stop), every gate somewhere in
/// it (its closed cells are its rhythm): over -42 dBFS (widened from -40 by
/// the 2 dB witch house's decks were trimmed at ears2b). (The floor was
/// set after measuring: with a held play's span taken from the ground's
/// last held slice, six moves fell to -41 to -61; read from its own steps,
/// the least is -35.)
#[test]
fn every_held_move_sounds_through_its_span() {
    use crate::pattern::score::Edit;
    let rate = RATE as f32;
    let s = breakcore(1, None).unwrap();
    let bpm = s.chart.bpm.get();
    let mut breaks: Score = Score::new(s.chart.clone());
    let mut held = Vec::new();
    for (name, p) in s.parts() {
        let Part::Tape { tape, out } = p else {
            continue;
        };
        if !name.ends_with("break") {
            continue;
        }
        breaks.tape(name, (**tape).clone(), out.clone()).unwrap();
        for c in &tape.phrases {
            for pl in c.plays.iter().filter(|pl| pl.steps > 1) {
                let at = |k: u32| c.at.plus(c.step.times(i64::from(k)).unwrap()).unwrap();
                let (a, b) = (at(pl.step).to_f64(), at(pl.step + pl.steps).to_f64());
                for e in &pl.edits {
                    match e {
                        Edit::Reverse => held.push(("reverse", a, b)),
                        Edit::Brake(_) => held.push(("stop", a, a + (b - a) / 2.0)),
                        Edit::Gate { .. } => held.push(("gate", a, b)),
                        _ => {}
                    }
                }
            }
        }
    }
    let audio = render(&breaks);
    for (what, a, b) in &held {
        let levels = measure::levels(&audio, rate, bpm, (*a, *b), 16, None);
        // (A gate is judged on its loudest sixteenth: on a sparse groove a
        // beat of it may hold nothing to let through.)
        // (A reverse opens on its material's tail, read backwards, and may
        // read only quiet tails: it is judged on its loudest sixteenth after
        // its first, which a play cut short by a wrong span leaves silent.)
        let least = match *what {
            "gate" => levels.iter().copied().fold(f32::MIN, f32::max),
            "reverse" => levels.iter().skip(1).copied().fold(f32::MIN, f32::max),
            _ => levels.iter().copied().fold(f32::MAX, f32::min),
        };
        assert!(
            least > -42.0,
            "the {what} at bar {a:.3} falls to {least:.1} dBFS"
        );
    }
}

/// Every world in one key: over three seeds of each world, wherever a tape
/// cut from the theme (its stems, the hook) plays a bar of the theme outside
/// a rest, that bar's chord is the song's chord there; and the theme's
/// pitches, the sub's, the pad's and the kick's are in the song's scale
/// (but notes the writer declares passing). (War metal's wall sat a major
/// third over its sub and its kick from its first drop, and a theme looped
/// two bars at a time played their chords over the song's: no law read
/// pitch.)
#[test]
fn every_world_plays_in_its_key() {
    use crate::pattern::breakcore::World;
    use crate::pattern::score::Edit;
    for world in World::ALL {
        for seed in [1, 2u64] {
            let s = breakcore(seed, Some(world)).unwrap();
            let h = s.harmony().unwrap();
            let held = |p: i32| h.scale & (1 << p.rem_euclid(12)) != 0;
            for (b, ps) in h.theme_notes.iter().enumerate() {
                if let Some(p) = ps.iter().find(|p| h.keyed && !held(**p)) {
                    panic!(
                        "{world:?} seed {seed}: the theme's bar {b} plays {p}, not in its scale"
                    );
                }
            }
            for (part, bar, p, passing) in &h.notes {
                assert!(
                    *passing || held(*p),
                    "{world:?} seed {seed}: the {part} plays {p} at bar {bar}, not in its scale"
                );
            }
            // (Two parts under MIDI 45: the sub against the theme's low
            // notes in every bar the theme or the hook plays.)
            let mut over: Vec<(i64, usize)> = Vec::new();
            for (name, part) in s.parts() {
                let Part::Tape { tape, .. } = part else {
                    continue;
                };
                if !(name.starts_with("theme ") || *name == "hook") {
                    continue;
                }
                for c in &tape.phrases {
                    over.extend(c.ground.iter().map(|g| (c.at.floor(), g / 16 % 8)));
                }
            }
            {
                let theme = &h.theme_notes;
                // (A dive, an octave's fall answering a stop, passes.)
                for (part, bar, p, _) in h.notes.iter().filter(|n| n.0 == "sub" && !n.3) {
                    for (_, tb) in over.iter().filter(|x| x.0 == *bar) {
                        for l in theme.get(*tb).into_iter().flatten() {
                            assert!(
                                *l >= crate::pattern::breakcore::LOW_REGISTER
                                    || crate::pattern::breakcore::bass_agrees(*l, *p),
                                "{world:?} seed {seed}: the {part} on {p} under the theme's {l} at bar {bar}"
                            );
                        }
                    }
                }
            }
            for (name, part) in s.parts() {
                let Part::Tape { tape, .. } = part else {
                    continue;
                };
                if !(name.starts_with("theme ") || *name == "hook") {
                    continue;
                }
                for c in &tape.phrases {
                    let bar = c.at.floor();
                    // (A tape played off by anything but octaves leaves the
                    // key.)
                    for e in c.plays.iter().flat_map(|pl| &pl.edits) {
                        if let Edit::Pitch(by) = e {
                            assert!(
                                by.rem_euclid(12.0) == 0.0,
                                "{world:?} seed {seed}: {name} at bar {bar} is played {by} semitones off"
                            );
                        }
                    }
                    let rest = |k: u32| {
                        (c.plays.iter()).any(|pl| {
                            (pl.step..pl.step + pl.steps).contains(&k)
                                && pl.edits.iter().any(|e| matches!(e, Edit::Rest))
                        })
                    };
                    let ours = h.bars.get(bar as usize).copied();
                    for (k, slice) in (0u32..).zip(&c.ground) {
                        if rest(k) {
                            continue;
                        }
                        let theirs = h.theme.get(slice / 16 % 8).copied();
                        assert_eq!(
                            theirs,
                            ours,
                            "{world:?} seed {seed}: {name} plays the theme's bar {} over bar {bar}'s chord",
                            slice / 16
                        );
                    }
                }
            }
        }
    }
}

/// After a song's dead stop nothing returns: in a dark song that ends on a
/// cut reaching its end (an unwinding, or a dead stop on an off
/// sixteenth), the whole mix from a 32nd of a bar after the stop to two
/// seconds past the end stays under -50 dBFS. (The room's return opened
/// again 78 ms after the stop and a wash came back 47 dB up.)
#[test]
fn after_a_dead_stop_nothing_returns() {
    use crate::pattern::breakcore::World;
    let rate = RATE as f32;
    let found = (1..=24u64).find_map(|seed| {
        let s = breakcore(seed, Some(World::Dark)).ok()?;
        let last = (s.moves().iter())
            .rfind(|c| c.what == crate::pattern::lane::Gesture::Cut && c.span.to() == s.chart.end)
            .map(|c| c.span.from())?;
        Some((seed, s, last))
    });
    let (seed, s, stop) = found.expect("no dark seed of 1..24 ends on a dead stop");
    let bpm = s.chart.bpm.get();
    let audio = measure::render(&s, 2.0).unwrap();
    let from = measure::frame(stop.to_f64() + 1.0 / 32.0, bpm, rate);
    let after = audio.get(2 * from..).unwrap_or(&[]);
    let most = (after.chunks(2 * 512))
        .map(|w| {
            let p = w.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / w.len().max(1) as f64;
            10.0 * p.max(1e-12).log10()
        })
        .fold(f64::MIN, f64::max);
    assert!(
        most < -50.0,
        "seed {seed}: {most:.1} dBFS returns after the dead stop at bar {:.3}",
        stop.to_f64()
    );
}

/// A build rises: in the first dark song (of seeds 1 to 8) whose first
/// build is not a slam (which by its nature thins to silence before the
/// drop), that build is no quieter in its last bar than in its first, each
/// read over its first three quarters (before the cut that ends it). (Its
/// barrages took the break away bar by bar and it lost 3 to 4 dB on the way
/// to the drop.)
#[test]
fn a_build_rises() {
    use crate::pattern::breakcore::World;
    let rate = RATE as f32;
    let found = (1..=8u64).find_map(|seed| {
        let s = breakcore(seed, Some(World::Dark)).ok()?;
        let kind = (s.drawn().iter())
            .find(|d| d.0 == "builds")
            .and_then(|d| d.1.split(", ").next().map(str::to_string))?;
        let build = (s.chart.sections.iter()).find(|x| x.name == "build")?;
        let span = (build.span.from().to_f64(), build.span.to().to_f64());
        (kind != "Slam").then_some((seed, s, kind, span))
    });
    let (seed, s, kind, (a, b)) =
        found.expect("no dark seed of 1..8 opens its builds with a rising one");
    // (Rendered to the build's end only: the time the law takes.)
    let mut upto = s.clone();
    upto.chart.end = Q::bars(b.ceil() as i64);
    let audio = render(&upto);
    let bpm = s.chart.bpm.get();
    let first = measure::loudness(&audio, rate, bpm, (a, a + 0.75));
    let last = measure::loudness(&audio, rate, bpm, (b - 1.0, b - 0.25));
    assert!(
        last >= first - 0.5,
        "seed {seed}: the {kind} build at bar {a} falls from {first:.1} to {last:.1} LUFS"
    );
}

fn thall_seeds(style: &str) -> impl Iterator<Item = u64> + '_ {
    let entry = genre_entry("thall").unwrap();
    (1..256).filter(move |&n| entry.styles[Genre::Thall.variation(n).unwrap()].name == style)
}

const THALL_STYLES: [&str; 8] = [
    "thall",
    "black",
    "deathcore",
    "melodeath",
    "doom",
    "ambient-thall",
    "polymetric",
    "doom-thall",
];

fn dubstep_seeds(style: &str) -> impl Iterator<Item = u64> + '_ {
    let entry = genre_entry("dubstep").unwrap();
    (0..128)
        .filter(move |&seed| entry.styles[Genre::Dubstep.variation(seed).unwrap()].name == style)
}
const DUBSTEP_STYLES: [&str; 5] = ["brostep", "riddim", "tearout", "deep", "colorbass"];
const TRAP_STYLES: [&str; 6] = ["haunted", "plugg", "rage", "noir", "sacred", "cloud"];

#[test]
fn numbered_trap_reaches_each_mood_and_its_players() {
    numbered_players(Genre::Trap, &TRAP_STYLES);
}

#[test]
fn numbered_dubstep_reaches_each_style_and_its_players() {
    numbered_players(Genre::Dubstep, &DUBSTEP_STYLES);
    let entry = genre_entry("dubstep").unwrap();
    for number in 0..128 {
        let s = write(Genre::Dubstep, number).unwrap();
        let index = Genre::Dubstep.variation(number).unwrap();
        let lens = &entry.styles[index];
        assert_eq!(lens.name, DUBSTEP_STYLES[index]);
        let (lo, hi) = lens.tempo.unwrap();
        assert!((lo..=hi).contains(&(s.chart.bpm.get() as f32)));
        let (_, Part::Wobble(w)) = s.parts().iter().find(|(name, _)| *name == "bass").unwrap()
        else {
            panic!("no wobble")
        };
        let [crate::pattern::tower::genre::Sound::Formant(preset, voice)] =
            lens.palette.unwrap().bass
        else {
            panic!("missing vowel")
        };
        assert_eq!(w.preset.name, preset.name);
        assert_eq!(w.preset.patch.noise, 0.0);
        let crate::pattern::score::Out::Strip(out) = &w.out else {
            panic!()
        };
        assert!(out.track.low_mono && out.track.crossover >= 150.0);
        assert!(
            out.lowpass
                .points()
                .iter()
                .all(|(_, hz)| *hz <= voice.ceiling_hz)
        );
        for drop in s.chart.sections.iter().filter(|sec| sec.name == "drop") {
            assert!(w.notes.iter().any(|n| drop.span.holds(n.at)));
            assert!(
                w.mouth
                    .as_ref()
                    .unwrap()
                    .depth
                    .points()
                    .iter()
                    .any(|(at, v)| drop.span.holds(*at) && *v > 0.4)
            );
        }
    }
}

fn numbered_players(genre: Genre, styles: &[&str]) {
    use std::collections::{HashMap, HashSet};
    let entry = genre_entry(genre.name()).unwrap();
    let mut heard = HashMap::new();
    for number in 0..384 {
        let s = write(genre, number).unwrap();
        let index = genre.variation(number).unwrap();
        let style = entry.styles[index].name;
        assert!(s.drawn().iter().any(|(k, v)| *k == "style" && v == style));
        for (role, seat) in s.drawn() {
            heard
                .entry((style, *role))
                .or_insert_with(HashSet::new)
                .insert(seat.clone());
        }
        let (_, Part::Kit(k)) = s.parts().iter().find(|p| p.0 == "kit").unwrap() else {
            panic!()
        };
        heard
            .entry((style, "kit"))
            .or_default()
            .insert(k.preset.name.to_owned());
    }
    for &style in styles {
        let pal = entry
            .styles
            .iter()
            .find(|l| l.name == style)
            .unwrap()
            .palette
            .unwrap();
        for (role, sounds) in [
            ("kit", pal.drums),
            ("bass", pal.bass),
            ("chords", pal.chords),
            ("lead", pal.lead),
            ("pad", pal.pad),
            ("colour", pal.colour),
        ] {
            let seats = &heard[&(style, role)];
            assert_eq!(seats.len(), sounds.len(), "{style} {role}: {seats:?}");
        }
    }
}

#[test]
fn rage_doubles_the_hook_and_stabs_under_it() {
    use crate::pattern::line::Line;
    for seed in (1..128)
        .filter(|&n| {
            let entry = genre_entry("trap").unwrap();
            entry.styles[Genre::Trap.variation(n).unwrap()].name == "rage"
        })
        .take(4)
    {
        let song = write(Genre::Trap, seed).unwrap();
        let arr = song.lift().unwrap();
        let notes = |name| {
            let Line::Notes(_, v) = &arr.tracks.iter().find(|t| t.name == name).unwrap().music
            else {
                panic!()
            };
            v.iter().flatten().collect::<Vec<_>>()
        };
        let lead = notes("lead");
        let doubled = notes("octave");
        assert_eq!(lead.len(), doubled.len());
        for (a, b) in lead.iter().zip(doubled) {
            assert_eq!((a.at, a.len), (b.at, b.len));
            assert!((b.v.pitch - a.v.pitch - 12.0).abs() < 0.01);
        }
        let stabs = notes("chords");
        assert!(!stabs.is_empty());
        assert!(stabs.iter().all(|n| n.len <= Q::sixteenths(2)));
    }
}

/// The sub plays alone down the middle. A triplet roll subdivides
/// one sixteenth into three hits, independently of tempo.
#[test]
fn trap_leaves_space_for_the_hook_and_the_808_slides() {
    use crate::pattern::score::{Out, Voiced};
    use synth::instruments::node::Band;
    let mut counts = std::collections::HashMap::new();
    let (mut written, mut answer) = (false, false);
    for seed in 0..384 {
        let index = Genre::Trap.variation(seed).unwrap();
        let count = counts.entry(index).or_insert(0);
        if seed >= 24 && *count >= 12 {
            continue;
        }
        *count += 1;
        let s = write(Genre::Trap, seed).unwrap();
        assert_eq!(s, write(Genre::Trap, seed).unwrap());
        assert!(
            s.parts()
                .iter()
                .all(|(_, p)| !matches!(p, Part::Tape { .. }))
        );
        let style = s
            .drawn()
            .iter()
            .find(|v| v.0 == "style")
            .unwrap()
            .1
            .as_str();
        lower(&s).unwrap();
        let (
            _,
            Part::Voiced {
                voice,
                out: Out::Strip(low),
            },
        ) = s.parts().iter().find(|p| p.0 == "bass").unwrap()
        else {
            panic!("missing 808")
        };
        let sub = voice.any().downcast_ref::<Voiced<Band>>().unwrap();
        use synth::instruments::node::band;
        match style {
            "atlanta" | "pluggnb" => assert_eq!(sub.recipe.preset, band::EIGHT_SPINZ),
            "ukdrill" => assert_eq!(sub.recipe.preset, band::EIGHT_GLIDE),
            "phonk" => assert_eq!(sub.recipe.preset, band::EIGHT_ZAY),
            _ => {}
        }
        assert!(low.track.low_mono && low.track.pan == 0.0 && low.track.crossover >= 150.0);
        assert!(
            sub.notes
                .windows(2)
                .all(|n| n[0].at.plus(n[0].len).unwrap() <= n[1].at)
        );
        let slide = sub
            .notes
            .iter()
            .any(|n| n.v.glide.is_some_and(|g| (g.to() - g.from()).abs() >= 5.0));
        let (_, Part::Kit(kit)) = s.parts().iter().find(|p| p.0 == "kit").unwrap() else {
            panic!("no kit")
        };
        assert!(
            kit.notes.iter().any(|n| {
                let Some(hz) = n.v.roll else { return false };
                let spacing = s.chart.bpm.get() / (240.0 * f64::from(hz));
                n.v.drum == Drum::Hat
                    && spacing <= 1.0 / 12.0
                    && spacing < n.len.to_f64()
                    && (48.0 * spacing - 1.0).abs() < 1e-4
                    && s.chart.sections.iter().any(|sec| {
                        sec.span.holds(n.at) && sec.role == crate::pattern::score::Role::Hard
                    })
            }),
            "{style} {seed}: no played triplet roll"
        );
        let arr = s.lift().unwrap();
        let hook = arr.tracks.iter().find(|t| t.name == "lead").unwrap();
        let crate::pattern::line::Line::Notes(_, voices) = &hook.music else {
            panic!("no hook")
        };
        let line = voices.first().unwrap();
        assert!(slide, "{style} {seed}: no 808 slide");
        for n in &sub.notes {
            written |= n.v.glide.is_some_and(|g| g.end() < Q::BAR);
            if let Some(g) = n.v.glide
                && g.end() == Q::BAR
            {
                let start = n.at.plus(n.len.scale(g.start()).unwrap()).unwrap();
                let end = n.at.plus(n.len.scale(g.end()).unwrap()).unwrap();
                answer |= end.den() != 1;
                assert!(
                    line.iter()
                        .all(|x| x.at >= end || x.at.plus(x.len).unwrap() <= start)
                );
            }
        }
        let mut statements = 0;
        for section in s
            .chart
            .sections
            .iter()
            .filter(|s| s.role == crate::pattern::score::Role::Hard)
        {
            let from = section.span.from().floor();
            for bar in from..section.span.to().floor() {
                let third = Q::sixteenths(bar * 16 + 8);
                let clap = kit
                    .notes
                    .iter()
                    .any(|n| n.at == third && n.v.drum == Drum::Clap);
                let fill = (bar - from) % 4 == 3
                    && kit
                        .notes
                        .iter()
                        .any(|n| n.at == third && matches!(n.v.drum, Drum::Ghost | Drum::Snare));
                assert!(
                    clap || fill,
                    "{style} seed {seed} bar {bar}: no clap or fill"
                );
                if (bar - from) % 2 == 1 {
                    let breath = Q::sixteenths(bar * 16 + 12);
                    assert!(
                        line.iter().all(
                            |n| n.at >= Q::bars(bar + 1) || n.at.plus(n.len).unwrap() <= breath
                        ),
                        "{style} seed {seed} bar {bar}: no breath"
                    );
                }
            }
            statements += 1;
            let space = section.span.len().unwrap().to_f64();
            let sounded = line
                .iter()
                .filter(|n| section.span.holds(n.at))
                .map(|n| n.len.to_f64())
                .sum::<f64>();
            assert!(
                sounded > 0.0 && sounded <= 0.8 * space,
                "{style} seed {seed}: {sounded} of {space} bars"
            );
        }
        assert!(statements >= 2, "{style} {seed}: one statement");
    }
    assert!(written && answer, "missing written bend or mid-bar answer");
    assert_eq!(counts.len(), genre_entry("trap").unwrap().styles.len());
    assert!(counts.values().all(|&n| n >= 12));
}

#[test]
fn metal_players_and_rests_follow_the_written_riff() {
    for style in THALL_STYLES {
        for seed in thall_seeds(style).take(4) {
            let s = write(Genre::Thall, seed).unwrap();
            lower(&s).unwrap();
            let (_, Part::Guitars(g)) = s.parts().iter().find(|p| p.0 == "chords").unwrap() else {
                panic!("no guitars")
            };
            let crate::pattern::score::Out::Bus { bus, .. } = g.out else {
                panic!("missing guitar bus")
            };
            let band = s.bus_of(bus).unwrap();
            assert_eq!(g.takes, 2);
            assert_eq!(g.guitar.patch.double, 0.0);
            assert!(band.strip.track.low_mono && band.drive.unwrap().crossover >= 600.0);
            assert!(
                g.notes
                    .iter()
                    .any(|n| n.v.glide.is_some_and(|v| v.to() < v.from()))
            );
            for n in &g.notes {
                let end = n.at.plus(n.len).unwrap();
                assert!(
                    band.strip
                        .silent
                        .iter()
                        .all(|rest| rest.to() <= n.at || rest.from() >= end)
                );
                if n.len < Q::sixteenths(1) {
                    assert!(band.strip.silent.iter().any(|rest| rest.from() == end));
                }
            }
        }
    }
}

/// Measure the section that carries the bass. A strong mono octave,
/// negligible side energy down low and a controlled top octave.
fn bass_balance(s: &Score, section: &str) {
    let audio = render(s);
    assert!(audio.iter().all(|x| x.is_finite()));
    let rate = RATE as f32;
    let (a, b) = span_of(s, section).unwrap();
    let frames = &audio[2 * measure::frame(a, s.chart.bpm.get(), rate)
        ..2 * measure::frame(b, s.chart.bpm.get(), rate)];
    let (mid, side): (Vec<_>, Vec<_>) = frames
        .as_chunks::<2>()
        .0
        .iter()
        .map(|f| ((f[0] + f[1]) * 0.5, (f[0] - f[1]) * 0.5))
        .unzip();
    let bands = |x: &[f32]| {
        dsp::measure::band_power(x, rate, 8192, 4096, &[(25.0, 150.0), (8000.0, 20000.0)])
    };
    let m = bands(&mid);
    let side = bands(&side);
    let total = dsp::measure::power(frames);
    assert!(
        m[0] > total * 0.05 && total > 1e-4,
        "{section}: sub {m:?}, total {total}"
    );
    assert!(side[0] < 0.02 * m[0], "{section}: mid {m:?}, side {side:?}");
    assert!(
        m[1] + side[1] < total * 0.08,
        "{section}: mid {m:?}, side {side:?}, total {total}"
    );
    if let Some(gap) = span_of(s, "gap") {
        let breath = measure::sixteenths(&audio, rate, s.chart.bpm.get(), gap, None);
        assert!(breath.last().unwrap() < &-60.0, "{breath:?}");
        let climax = measure::loudness(&audio, rate, s.chart.bpm.get(), (gap.0 - 0.5, gap.0));
        let drop = measure::loudness(&audio, rate, s.chart.bpm.get(), (a, b));
        assert!(drop > climax, "drop {drop}, climax {climax}");
    }
}

#[test]
fn trap_sub_is_centered_and_clear() {
    for seed in 0..6 {
        bass_balance(&write(Genre::Trap, seed).unwrap(), "verse");
    }
}

#[test]
fn dubstep_styles_move_on_the_beat_and_leave_room_for_the_sub() {
    for style in DUBSTEP_STYLES {
        let seed = dubstep_seeds(style).next().unwrap();
        let score = write(Genre::Dubstep, seed).unwrap();
        let drop = score
            .chart
            .sections
            .iter()
            .find(|s| s.name == "drop")
            .unwrap()
            .span;
        let w = score
            .parts()
            .iter()
            .find_map(|p| match &p.1 {
                Part::Wobble(w) => Some(w),
                _ => None,
            })
            .unwrap();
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
        bass_balance(&score, "drop");
    }
}

#[test]
fn a_slide_and_hat_roll_allocate_nothing_in_the_mixer() {
    use assert_no_alloc::{assert_no_alloc, violation_count};
    let s = write(Genre::Trap, 1).unwrap();
    let song = lower(&s).unwrap();
    let (a, _) = span_of(&s, "verse").unwrap();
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

/// Through every cut the lane publishes, every break deck rests: each
/// step of each of its phrases inside the cut is held by a play that is a
/// rest (a step with no play written sounds). Songs whose sections lay
/// the other deck's hats over the first are among them.
#[test]
fn a_cut_rests_every_break_deck() {
    use crate::pattern::breakcore::World;
    use crate::pattern::lane::Gesture;
    use crate::pattern::score::Edit;
    let drawn = (1u64..=4).map(|seed| (seed, None));
    let worlds = [(7, Some(World::Dark)), (11, Some(World::Neurofunk))];
    let mut cuts = 0;
    for (seed, world) in drawn.chain(worlds) {
        let s = breakcore(seed, world).unwrap();
        for c in s.moves().iter().filter(|c| c.what == Gesture::Cut) {
            cuts += 1;
            let (from, to) = (c.span.from().to_f64(), c.span.to().to_f64());
            for (name, part) in s.parts() {
                let Part::Tape { tape, .. } = part else {
                    continue;
                };
                if !name.ends_with("break") {
                    continue;
                }
                for p in &tape.phrases {
                    let (at, step) = (p.at.to_f64(), p.step.to_f64());
                    for k in 0..p.ground.len() as u32 {
                        let (a, b) = (at + step * f64::from(k), at + step * f64::from(k + 1));
                        if b <= from + 1e-9 || a >= to - 1e-9 {
                            continue;
                        }
                        let rested = p.plays.iter().any(|pl| {
                            (pl.step..pl.step + pl.steps.max(1)).contains(&k)
                                && pl.edits.contains(&Edit::Rest)
                        });
                        assert!(
                            rested,
                            "seed {seed} {world:?}: {name} plays step {k} of bar {at} through \
                             the cut at bar {from}"
                        );
                    }
                }
            }
        }
    }
    assert!(cuts > 20, "{cuts} cuts read");
}

/// Seed 4 (its breaks are swung), and its deck `part` alone over the
/// song's first `bars` bars, through a master that does nothing, its
/// loudest sample 1.
fn swung_deck(part: &str, bars: i64) -> (Score, Vec<f32>) {
    let s = breakcore(4, None).unwrap();
    let mut alone = s.clone();
    alone.chart.end = Q::bars(bars);
    alone.chart.desk.master = dsp::MasterSettings {
        shelf_db: 0.0,
        ratio: 1.0,
        makeup_db: 0.0,
        drive: 0.0,
        ceiling_db: -0.1,
        ..alone.chart.desk.master
    };
    for (name, _) in s.parts() {
        if *name != part {
            alone = alone.silenced(name).unwrap();
        }
    }
    let mono: Vec<f32> = render(&alone)
        .chunks(2)
        .map(|f| 0.5 * (f[0] + f[1]))
        .collect();
    let peak = mono.iter().fold(0.0f32, |p, x| p.max(x.abs()));
    assert!(peak > 0.0, "{part} is silent");
    (s, mono.iter().map(|x| x / peak).collect())
}

/// A slice that starts late on its swung stroke is shorter than its step:
/// its play must not read on into the drum after it before the step ends.
/// Seed 4's other break is swung: of its plain plays, over the switch's
/// first bars, of a slice a millisecond and a half or more short of its
/// step, none bends the wave in the 1.3 to 0.7 ms before its step ends by
/// a fiftieth of the deck's loudest sample. (Unkept, the drum after the
/// slice was begun there, a jump of a third of the loudest sample; what a
/// strip's filters ring on with after a play is shut does not bend.)
#[test]
fn a_swung_slice_does_not_strike_the_next_drum_early() {
    use crate::pattern::lower::{Tapes, lower_seen};
    use crate::pattern::score::Edit;
    let (s, deck) = swung_deck("other break", 32);
    let (rate, bpm) = (RATE as f32, s.chart.bpm.get());
    let (index, tape) = (s.parts().iter().enumerate())
        .find_map(|(i, p)| match &p.1 {
            Part::Tape { tape, .. } if p.0 == "other break" => Some((i, tape)),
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
        .filter(|c| (24.0..31.0).contains(&c.at.to_f64()))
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
/// joins of seed 4's lead break (its first drop) at which a plain play
/// would read on into a snare, no more than one in ten clicks.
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
    let (s, deck) = swung_deck("lead break", 24);
    let (rate, bpm) = (RATE as f32, s.chart.bpm.get());
    let (index, tape) = (s.parts().iter().enumerate())
        .find_map(|(i, p)| match &p.1 {
            Part::Tape { tape, .. } if p.0 == "lead break" => Some((i, tape)),
            _ => None,
        })
        .unwrap();
    let seen = lower_seen(&s, None, &mut Tapes::default()).unwrap().1;
    let slices = &seen.iter().find(|x| x.part == index).unwrap().slices;
    let mut joins = Vec::new();
    for c in tape.phrases.iter().filter(|c| c.at.to_f64() < 23.0) {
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

/// Count a multiset of (when, how long, what), not just its size: two
/// copies of one note cannot make good a silently discarded second note.
fn check_assignment(s: &Score, band: crate::pattern::band::Band, own: bool) {
    use crate::pattern::line::Line;
    let (new, reports) = s.given_to(&band).unwrap();
    assert_eq!((new.clone(), reports.clone()), s.given_to(&band).unwrap());
    assert_eq!(s.parts().len(), reports.len());
    let bpm = s.chart.bpm.get();
    assert_eq!(s.chart, new.chart);
    let mut want = Vec::new();
    let mut got = Vec::new();
    for (before, report) in s.parts().iter().zip(reports) {
        assert_eq!(before.0, report.name);
        if own {
            assert!(report.missed.is_empty(), "{report:?}");
            assert!(
                report
                    .voices
                    .iter()
                    .all(|v| v.as_ref().unwrap().octaves == 0)
            );
        }
        let mut missed = std::collections::BTreeSet::new();
        for (i, _) in &report.missed {
            assert!(*i < report.given && missed.insert(*i));
        }
        match before.1.line(bpm).unwrap() {
            Line::Notes(_, voices) => {
                assert_eq!(voices.len(), report.voices.len());
                let mut i = 0;
                for (voice, seat) in voices.iter().zip(&report.voices) {
                    for n in voice {
                        if !missed.contains(&i) {
                            let seat = seat.as_ref().unwrap();
                            let shift = (seat.octaves * 12) as f32;
                            want.push((seat.part, n.at, n.len, (n.v.pitch + shift).to_bits()));
                        }
                        i += 1;
                    }
                }
                assert_eq!(i, report.given);
            }
            Line::Sweeps(a) => {
                assert_eq!(a.len(), report.given);
                if missed.is_empty() {
                    let after = new.parts().iter().find(|p| p.0 == report.name).unwrap();
                    assert_eq!(Line::Sweeps(a), after.1.line(bpm).unwrap());
                }
            }
            Line::Drums(a) => {
                assert_eq!(a.len(), report.given);
                assert!(missed.is_empty());
                let after = new.parts().iter().find(|p| p.0 == report.name).unwrap();
                assert_eq!(Line::Drums(a), after.1.line(bpm).unwrap());
            }
        }
    }
    for (name, part) in new.parts() {
        if let Line::Notes(_, voices) = part.line(bpm).unwrap() {
            got.extend(
                voices
                    .iter()
                    .flatten()
                    .map(|n| (*name, n.at, n.len, n.v.pitch.to_bits())),
            );
        }
    }
    want.sort();
    got.sort();
    assert_eq!(want, got);
}

fn own_players(s: &Score) -> crate::pattern::band::Band {
    use synth::instruments::node;
    let kit = s
        .parts()
        .iter()
        .find_map(|(_, p)| match p {
            Part::Kit(k) => Some(k.preset),
            _ => None,
        })
        .unwrap();
    let mut band = crate::pattern::band::Band::new(kit);
    for (_, part) in s.parts() {
        let role = part.line(s.chart.bpm.get()).unwrap().role();
        band = match part {
            Part::Guitars(g) => band.guitar(role, "strings", g.guitar, g.takes),
            Part::Pads(p) => band.pad(role, "pad", p.setting),
            Part::Wobble(w) => band.listed(
                role,
                "wobble",
                node::Wobble::new(w.preset),
                Some(node::Wobble::PITCH),
            ),
            Part::Kit(k) => {
                assert_eq!(k.preset, kit);
                band
            }
            Part::Voiced { .. }
                if matches!(
                    part.line(s.chart.bpm.get()).unwrap(),
                    crate::pattern::line::Line::Sweeps(_)
                ) =>
            {
                band.listed(
                    role,
                    "rise",
                    node::Riser::new(node::riser::NOISE),
                    Some(node::Riser::PITCH),
                )
            }
            Part::Voiced { .. } => band.listed(role, "voiced", node::Grand::new(), None),
            _ => panic!("no player for this part"),
        };
    }
    band
}

#[test]
fn a_line_back_to_its_player_keeps_every_pitch_and_time() {
    for seed in 1..=8 {
        let a = write(Genre::Thall, seed).unwrap();
        check_assignment(&a, own_players(&a), true);
        let b = write(Genre::Dubstep, seed).unwrap();
        check_assignment(&b, own_players(&b), true);
    }
}

#[test]
fn every_note_is_given_or_reported_even_on_a_single_voice() {
    use synth::instruments::{Kind as Role, node};
    for seed in 1..=6 {
        let s = write(Genre::Thall, seed).unwrap();
        let mut band = crate::pattern::band::Band::new(node::kit::TR909);
        for role in [Role::Chords, Role::Bass, Role::Lead, Role::Pad] {
            band = band.listed(
                role,
                "wobble",
                node::Wobble::new(node::wobble::GROWL),
                Some(node::Wobble::PITCH),
            );
        }
        check_assignment(&s, band, false);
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
    let s = write(Genre::Thall, 1).unwrap();
    let mut band = Band::new(node::kit::TR909);
    for role in [Role::Chords, Role::Bass, Role::Lead, Role::Pad] {
        band = band.listed(
            role,
            "one",
            node::Wobble::new(node::wobble::GROWL),
            Some(node::Wobble::PITCH),
        );
    }
    let (_, reports) = s.given_to(&band).unwrap();
    let report = reports.iter().find(|p| p.role == Role::Chords).unwrap();
    assert!(report.missed.iter().any(|(_, r)| *r == Reason::NoSeat));
    let band = band.pad(Role::Chords, "upper", node::pad::DARK.pad);
    let (new, reports) = s.given_to(&band).unwrap();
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
    check_assignment(&s, band, false);
}

#[test]
fn one_seat_can_move_voices_in_opposite_octaves_but_never_split_one() {
    use crate::pattern::band::{Band, Reason};
    use crate::pattern::form::Placed;
    use crate::pattern::score::{Out, Pads, Pitch, Strip, Swelled, Vel};
    use synth::instruments::{Kind as Role, node};
    let original = write(Genre::Dubstep, 1).unwrap();
    let mut s = Score::new(original.chart);
    let mut notes = Vec::new();
    for (bar, low, high) in [(0, 12, 115), (1, 24, 103)] {
        for pitch in [low, high] {
            notes.push(Placed {
                at: Q::bars(bar),
                len: Q::BAR,
                v: Swelled {
                    pitch: Pitch::new(pitch).unwrap(),
                    vel: Vel::pct::<75>(),
                },
            });
        }
    }
    s.pads(
        "pair",
        Pads {
            setting: node::pad::DARK.pad,
            notes,
            out: Out::Strip(Strip::plain(synth::fx::desk::Track::PLAIN)),
        },
    )
    .unwrap();
    let empty = Band::new(node::kit::TIGHT);
    let (_, reports) = s.given_to(&empty).unwrap();
    assert_eq!(reports[0].missed.len(), 4);
    assert!(
        reports[0]
            .missed
            .iter()
            .all(|(_, why)| *why == Reason::NoSeat)
    );
    let band = empty.listed(Role::Pad, "keys", node::Grand::new(), None);
    let (_, reports) = s.given_to(&band).unwrap();
    let seats = &reports[0].voices;
    assert_eq!(seats[0].as_ref().unwrap().octaves, 1);
    assert_eq!(seats[1].as_ref().unwrap().octaves, -1);
    assert!(reports[0].missed.is_empty());
    check_assignment(&s, band, false);
}

/// Every acoustic kit part across thall styles and song numbers is played by one human drummer: one `Part::Kit` (so
/// kicks and snare share the kit's air), playable with zero dropped strokes
/// and zero body-audit faults, with living velocity variation and micro-timing
/// (not grid-quantized flat hits), and same-run deterministic.
#[test]
fn thall_acoustic_kit_is_played_by_a_body() {
    use crate::pattern::body::{Clock, Drummer, Stroke as BodyStroke};
    use std::collections::{BTreeMap, BTreeSet};
    use synth::instruments::node::{Kit, KitAir};

    for style in THALL_STYLES {
        for seed in thall_seeds(style).take(4) {
            let score = write(Genre::Thall, seed).unwrap();
            assert_eq!(
                score,
                write(Genre::Thall, seed).unwrap(),
                "{style:?} seed {seed}"
            );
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
                    step: f16.floor() as i64,
                    piece: n.v.drum,
                    loud: f64::from(n.v.vel.get()),
                    late: 0,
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
                gravity: style == "black",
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

    for style in THALL_STYLES {
        let s = write(Genre::Thall, thall_seeds(style).next().unwrap()).unwrap();
        assert_eq!(
            air_nodes(&lower(&s).unwrap()),
            1,
            "thall {style:?} shares air"
        );
    }
    for style in DUBSTEP_STYLES {
        let s = write(Genre::Dubstep, dubstep_seeds(style).next().unwrap()).unwrap();
        assert_eq!(
            air_nodes(&lower(&s).unwrap()),
            0,
            "dubstep {style:?} is dry"
        );
    }
    for seed in 0..6 {
        let s = write(Genre::Trap, seed).unwrap();
        assert_eq!(air_nodes(&lower(&s).unwrap()), 0, "trap {seed} is dry");
    }

    // Physical coupling check: a lone kick with the kick strip muted (-90 dB)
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

/// Trap, thall and dubstep all compose full-length songs (90..=360s, default ~170s)
/// across all 6 musical roles, with returning hard sections that diverge from their
/// first statement and distinct palettes/notes across seeds.
#[test]
fn trap_thall_and_dubstep_are_full_length_six_role_and_develop() {
    fn check(name: &str, s_mid: &Score, s_other: &Score) {
        let mid = s_mid.chart.end.to_f64() * 240.0 / s_mid.chart.bpm.get();
        assert!(
            (mid / 170.0 - 1.0).abs() <= 0.06,
            "{name} length off: {mid:.1}s"
        );

        let arr = s_mid.lift().unwrap();
        let active_tracks = arr
            .tracks
            .iter()
            .filter(|t| {
                t.music.count() > 0 && !matches!(t.music, crate::pattern::line::Line::Sweeps(_))
            })
            .count();
        assert_eq!(
            active_tracks, 6,
            "{name}: expected six active tracks, got {active_tracks}"
        );
        // (What a lifted part's role is called follows its instrument: a
        // hook on a piano reads as chords. Four are always told apart.)
        let roles: std::collections::BTreeSet<_> = arr
            .tracks
            .iter()
            .filter(|t| t.music.count() > 0)
            .map(|t| t.role as u8)
            .collect();
        assert!(
            roles.len() >= 4,
            "{name}: expected at least four lifted roles, got {roles:?}"
        );

        let hard: Vec<_> = s_mid
            .chart
            .sections
            .iter()
            .filter(|sec| sec.role == crate::pattern::score::Role::Hard)
            .collect();
        assert!(hard.len() >= 2, "{name}: expected >= 2 hard sections");
        let first_bar = hard[0].span.from().floor();
        let last_bar = hard[hard.len() - 1].span.from().floor();
        let window_sig = |bar: i64| -> Vec<String> {
            arr.tracks
                .iter()
                .map(|tr| match &tr.music {
                    crate::pattern::line::Line::Notes(_, voices) => {
                        let ns: Vec<_> = voices
                            .iter()
                            .flatten()
                            .filter(|n| (bar..bar + 4).contains(&n.at.floor()))
                            .map(|n| {
                                format!(
                                    "{:?}:{}",
                                    n.at.minus(Q::bars(bar)).unwrap(),
                                    n.v.pitch as i32
                                )
                            })
                            .collect();
                        format!("{}:{ns:?}", tr.name)
                    }
                    crate::pattern::line::Line::Drums(notes) => {
                        let ns: Vec<_> = notes
                            .iter()
                            .filter(|n| (bar..bar + 4).contains(&n.at.floor()))
                            .map(|n| {
                                format!("{:?}:{:?}", n.at.minus(Q::bars(bar)).unwrap(), n.v.drum)
                            })
                            .collect();
                        format!("{}:{ns:?}", tr.name)
                    }
                    crate::pattern::line::Line::Sweeps(_) => String::new(),
                })
                .collect()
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

    check(
        "trap",
        &write(Genre::Trap, 1).unwrap(),
        &write(Genre::Trap, 2).unwrap(),
    );
    check(
        "thall",
        &write(Genre::Thall, 1).unwrap(),
        &write(Genre::Thall, 2).unwrap(),
    );
    check(
        "dubstep",
        &write(Genre::Dubstep, 1).unwrap(),
        &write(Genre::Dubstep, 2).unwrap(),
    );
}
