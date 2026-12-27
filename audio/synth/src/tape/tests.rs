//! The tape laws: each a case a wrong design fails.

use crate::song::{
    Beat, BuildError, Curve, Db, EngineFrame, Seconds, Semitones, Song, SongBuilder,
};
use crate::song::{SongFrame, Tempo, TempoMap};
use crate::tape::reel::PIECE;
use crate::tape::{
    Bends, Brake, Capture, Cloud, Deck, Edges, Gate, Glide, Material, Phrase, Reach, Reader,
};
use crate::tape::{Recording, Reel, Strokes, Tap, TapeBeat, TapeError, TapeFrame, capture};
use assert_no_alloc::{assert_no_alloc, violation_count};
use std::f32::consts::TAU;
use std::num::NonZeroU32;
use std::sync::Arc;

/// Counts every allocation and free made inside `assert_no_alloc`.
const RATE: u32 = 48_000;
/// Frames a beat lasts at 120 bpm, and a sixteenth.
const BEAT: usize = RATE as usize / 2;
const STEP: usize = BEAT / 4;

type Made = Result<Phrase<()>, TapeError>;

fn clock(rate: u32, mbpm: u32) -> TempoMap {
    let t = Tempo::hold(mbpm).unwrap();
    TempoMap::anchored(rate, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, t)]).unwrap()
}

fn map() -> TempoMap {
    clock(RATE, 120_000)
}

fn sixteenths(n: i64) -> Beat {
    Beat::parts::<4>(n)
}

/// A reel of `frames` frames at `rate`, each side a function of the frame.
fn reel_at(rate: u32, frames: usize, f: impl Fn(usize) -> [f32; 2]) -> Arc<Reel> {
    let out: Vec<f32> = (0..frames).flat_map(&f).collect();
    Arc::new(Reel::stereo(rate, &out).unwrap())
}

fn reel_of(frames: usize, f: impl Fn(usize) -> [f32; 2]) -> Arc<Reel> {
    reel_at(RATE, frames, f)
}

/// Tones apart on each side, and a sweep: never silent, never periodic.
fn reel(frames: usize) -> Arc<Reel> {
    reel_of(frames, |i| {
        let t = i as f32 / RATE as f32;
        let sweep = (t * (300.0 + 4_000.0 * t) * TAU).sin();
        [
            0.3 * (t * 220.0 * TAU).sin() + 0.1 * sweep,
            0.3 * (t * 331.0 * TAU).sin() - 0.1 * sweep,
        ]
    })
}

/// A sine of `hz` on both sides, at `amp`, at `rate`.
fn sine_at(rate: u32, frames: usize, hz: f64, amp: f64) -> Arc<Reel> {
    let tau = std::f64::consts::TAU;
    reel_at(rate, frames, |i| {
        [(amp * (i as f64 * hz / f64::from(rate) * tau).sin()) as f32; 2]
    })
}

fn sine(frames: usize, hz: f64, amp: f64) -> Arc<Reel> {
    sine_at(RATE, frames, hz, amp)
}

/// A builder at 120 bpm whose deck plays `reel` (performed at 120 too):
/// the phrase `phrase` makes of the reel cut in sixteenths, from beat 1,
/// out on channels 0 and 1; `more` adds what else the song holds.
fn builder_of(
    reel: Arc<Reel>,
    phrase: impl FnOnce(Phrase<()>) -> Made,
    more: impl FnOnce(&mut SongBuilder, &Material<()>),
) -> SongBuilder {
    let mut s = SongBuilder::new(map());
    let mut m = Material::given(&mut s, reel, map(), []).unwrap();
    let grid = m.grid(TapeBeat::sixteenths(1)).unwrap();
    let p = phrase(m.straight(&grid, Reach::Onward).unwrap()).unwrap();
    m.write(&mut s, Beat::whole(1), sixteenths(1), &p).unwrap();
    s.output_pair(m.deck().pair(), [0, 1]);
    more(&mut s, &m);
    s
}

fn song_of(reel: Arc<Reel>, phrase: impl FnOnce(Phrase<()>) -> Made) -> Song {
    builder_of(reel, phrase, |_, _| {}).build().unwrap()
}

/// The first `frames` frames, from the start, interleaved.
fn render(song: &Song, frames: usize) -> Vec<f32> {
    crate::mixer::render(song, frames, 2).unwrap()
}

/// `frames` frames of `song` from song frame `from` (a seek there), pulled
/// `size` frames at a time, each pull inside `assert_no_alloc`.
fn pulled(song: &Song, from: usize, frames: usize, size: usize) -> Vec<f32> {
    let config = crate::mixer::Config {
        rate: RATE,
        ..crate::mixer::Config::default()
    };
    let (mut host, engine) = crate::mixer::Host::new(&config).unwrap();
    host.seek_at(song, EngineFrame(0), SongFrame(from as u64))
        .unwrap();
    let mut r = crate::mixer::Render::new(engine);
    let mut out = vec![0.0; frames * 2];
    for chunk in out.chunks_mut(size * 2) {
        let before = violation_count();
        assert_no_alloc(|| r.pull(chunk, 2));
        assert_eq!(
            violation_count(),
            before,
            "allocation or free while playing"
        );
    }
    out
}

/// The largest step from a frame to the next on either side over `frames`.
fn steepest(out: &[f32], frames: std::ops::Range<usize>) -> f32 {
    frames
        .flat_map(|i| [0, 1].map(|c| (out[2 * (i + 1) + c] - out[2 * i + c]).abs()))
        .fold(0.0, f32::max)
}

/// The mean square of both sides over `frames`.
fn power(out: &[f32], frames: std::ops::Range<usize>) -> f64 {
    let n = frames.len().max(1) as f64;
    frames
        .flat_map(|i| [out[2 * i], out[2 * i + 1]])
        .map(|x| f64::from(x) * f64::from(x))
        .sum::<f64>()
        / (2.0 * n)
}

/// The left side's frequency over `frames` (Hz): from its first to its last
/// upward zero crossing, each found between frames.
fn pitch(out: &[f32], frames: std::ops::Range<usize>) -> f64 {
    let ups: Vec<f64> = (frames.start..frames.end - 1)
        .filter(|&i| out[2 * i] <= 0.0 && out[2 * i + 2] > 0.0)
        .map(|i| {
            let (a, b) = (f64::from(out[2 * i]), f64::from(out[2 * i + 2]));
            i as f64 + a / (a - b)
        })
        .collect();
    match (ups.first(), ups.last()) {
        (Some(a), Some(b)) if b > a => (ups.len() - 1) as f64 * f64::from(RATE) / (b - a),
        _ => 0.0,
    }
}

fn cents(hz: f64, want: f64) -> f64 {
    1_200.0 * (hz / want).log2()
}

/// A play at speed 1, forward, with hard edges, equals its reel frame for
/// frame (the head is on whole frames: no interpolation); a reversed play of
/// a stretch is that stretch backwards. Between frames (a play a fifth
/// down), both readers are within -80 dB of the tone the reel holds.
#[test]
fn straight_is_the_reel_reverse_is_it_backwards_and_between_is_bounded() {
    let r = reel(BEAT);
    let song = song_of(r.clone(), |p| p.hold(0, 4)?.edges(0, Edges::HARD));
    let out = render(&song, 3 * BEAT);
    let [left, right] = r.channels();
    for i in 0..BEAT - 1 {
        assert_eq!(out[2 * (BEAT + i)], left[i], "left {i}");
        assert_eq!(out[2 * (BEAT + i) + 1], right[i], "right {i}");
    }
    let song = song_of(r.clone(), |p| {
        p.hold(0, 4)?.reverse(0)?.edges(0, Edges::HARD)
    });
    let out = render(&song, 3 * BEAT);
    for i in 0..BEAT {
        assert_eq!(out[2 * (BEAT + i)], left[BEAT - 1 - i], "reversed {i}");
    }
    // A play of its own span, written longer than the span lasts, plays the
    // span and then nothing (onward, it reads on into what follows).
    let span = |reach: Reach| {
        let mut s = SongBuilder::new(map());
        let mut m = Material::<()>::given(&mut s, reel(2 * BEAT), map(), []).unwrap();
        let first = m
            .slice(TapeBeat::ZERO, TapeBeat::new(Beat::whole(1)))
            .unwrap();
        let p = m.straight(&[first], reach).unwrap();
        m.write(&mut s, Beat::whole(1), Beat::whole(2), &p).unwrap();
        s.output_pair(m.deck().pair(), [0, 1]);
        render(&s.build().unwrap(), 4 * BEAT)
    };
    let past = 2 * BEAT + 400..3 * BEAT;
    assert!(
        span(Reach::Span)[2 * past.start..2 * past.end]
            .iter()
            .all(|x| *x == 0.0)
    );
    assert!(power(&span(Reach::Onward), past) > 1e-3);

    let tone = sine(2 * BEAT, 1_000.0, 0.5);
    for reader in [Reader::Sinc, Reader::Cubic] {
        let song = song_of(tone.clone(), |p| {
            p.hold(0, 8)?
                .pitch(0, -7.0)?
                .edges(0, Edges::HARD)?
                .reader(0, reader)
        });
        let out = render(&song, 3 * BEAT);
        let speed = (-7.0f64 / 12.0).exp2();
        let worst = (BEAT + 64..2 * BEAT)
            .map(|i| {
                let turn = (i - BEAT) as f64 * speed * 1_000.0 / f64::from(RATE);
                let want = 0.5 * (turn * std::f64::consts::TAU).sin();
                (f64::from(out[2 * i]) - want).abs()
            })
            .fold(0.0, f64::max);
        let db = 20.0 * (worst / 0.5).log10();
        println!("{reader:?} between frames: {db:.1} dB");
        assert!(db < -80.0, "{reader:?}: {db:.1} dB off the tone");
    }
}

/// The fit, where material, reel and song differ: a reel at 44.1 kHz of
/// material played at 100 bpm, in a song at 48 kHz and 150 bpm. Held over a
/// bar, its sixteenths land on the song's sixteenths (to the frame); a tone
/// on it is heard at the fit's ratio (1.5) as a tape, and at its own pitch
/// in grains.
#[test]
fn a_fit_lands_on_song_steps_and_moves_pitch_only_as_a_tape() {
    let (rate, frames) = (44_100, 105_840);
    let clicks = reel_at(rate, frames, |i| {
        [if i % 6_615 == 0 { 1.0 } else { 0.0 }; 2]
    });
    let tone = sine_at(rate, frames, 1_000.0, 0.5);
    let fast = clock(RATE, 150_000);
    let play = |reel: Arc<Reel>, grains: bool| {
        let mut s = SongBuilder::new(fast.clone());
        let mut m = Material::<()>::given(&mut s, reel, clock(rate, 100_000), []).unwrap();
        let grid = m.grid(TapeBeat::sixteenths(1)).unwrap();
        let mut p = m
            .straight(&grid, Reach::Onward)
            .unwrap()
            .hold(0, 16)
            .unwrap();
        p = p.edges(0, Edges::HARD).unwrap();
        if grains {
            p = p.grains(0, Cloud::STRETCH).unwrap();
        }
        m.write(&mut s, Beat::whole(1), sixteenths(1), &p).unwrap();
        s.output_pair(m.deck().pair(), [0, 1]);
        render(&s.build().unwrap(), 5 * 19_200)
    };
    let out = play(clicks, false);
    for k in 0..16 {
        let want = 19_200 + 4_800 * k;
        let peak = (want - 200..want + 200)
            .max_by(|a, b| out[2 * a].abs().total_cmp(&out[2 * b].abs()))
            .unwrap_or(0);
        assert!(
            peak.abs_diff(want) <= 1,
            "sixteenth {k} at {peak}, not {want}"
        );
    }
    let body = 19_200 + 9_600..19_200 + 48_000;
    let tape = pitch(&play(tone.clone(), false), body.clone());
    let grains = pitch(&play(tone, true), body);
    println!("fit: as a tape {tape:.2} Hz, in grains {grains:.2} Hz");
    assert!(cents(tape, 1_500.0).abs() < 3.0, "a tape at {tape:.2} Hz");
    assert!(
        cents(grains, 1_000.0).abs() < 3.0,
        "grains at {grains:.2} Hz"
    );
}

/// A brake ends in silence, not on a held sample: in the last tenth of its
/// gesture its level and mean are under -20 dB of its body (a head stopped
/// on a sample would hold it near the body's level), after it there
/// is nothing at all, and on the way no step is steeper than the reel's own.
#[test]
fn a_brake_ends_in_silence_without_holding() {
    let r = reel(BEAT);
    let song = song_of(r.clone(), |p| p.hold(0, 4)?.brake(0, Brake::new(1.5)?));
    let out = render(&song, 3 * BEAT);
    let body = power(&out, BEAT..BEAT + BEAT / 4);
    let last = 2 * BEAT - BEAT / 10..2 * BEAT;
    let mean = last.clone().map(|i| f64::from(out[2 * i])).sum::<f64>() / last.len() as f64;
    let quiet = 10.0 * (power(&out, last) / body).log10();
    let held = 20.0 * (mean.abs() / body.sqrt()).log10();
    println!("brake: last tenth {quiet:.1} dB, its mean {held:.1} dB");
    assert!(
        quiet < -20.0 && held < -20.0,
        "{quiet:.1} dB, mean {held:.1} dB"
    );
    assert!(
        out[2 * (2 * BEAT)..6 * BEAT].iter().all(|x| *x == 0.0),
        "silent after"
    );
    let [l, rr] = r.channels();
    let own = (0..BEAT - 1)
        .flat_map(|i| [(l[i + 1] - l[i]).abs(), (rr[i + 1] - rr[i]).abs()])
        .fold(0.0f32, f32::max);
    assert!(steepest(&out, BEAT..2 * BEAT) <= own, "a click on the way");
}

/// A held play on a ground whose slices do not follow one another (a
/// chopped bar: a later slice first, then earlier ones) reads its own steps
/// from its first slice, forward or reversed: it sounds through every one of
/// them and is silent after.
#[test]
fn a_held_play_on_a_chopped_ground_sounds_through_its_steps() {
    for reversed in [false, true] {
        let mut s = SongBuilder::new(map());
        let mut m = Material::<()>::given(&mut s, reel(2 * BEAT), map(), []).unwrap();
        let grid = m.grid(TapeBeat::sixteenths(1)).unwrap();
        // (Slice 2 held four steps: the ground's fourth is slice 3, which
        // ends two steps after slice 2 does.)
        let order = [2usize, 0, 1, 3, 4, 5, 6, 7];
        let ground: Vec<_> = order.iter().map(|i| grid[*i].clone()).collect();
        let mut p = m
            .straight(&ground, Reach::Span)
            .unwrap()
            .hold(0, 4)
            .unwrap();
        if reversed {
            p = p.reverse(0).unwrap();
        }
        let p = p.rest(4).unwrap().hold(4, 4).unwrap();
        m.write(&mut s, Beat::whole(1), sixteenths(1), &p).unwrap();
        s.output_pair(m.deck().pair(), [0, 1]);
        let out = render(&s.build().unwrap(), 3 * BEAT);
        let step = BEAT / 4;
        for k in 0..4 {
            // (Inside each step, past its edges.)
            let at = BEAT + k * step + step / 8..BEAT + (k + 1) * step - step / 8;
            let p = power(&out, at);
            assert!(p > 1e-3, "reversed {reversed}: step {k} at {p:e}");
        }
        assert!(
            power(&out, 2 * BEAT + step / 4..3 * BEAT) < 1e-9,
            "reversed {reversed}: sounds after"
        );
    }
}

#[test]
fn a_fixed_read_can_be_shorter_or_longer_than_the_written_play() {
    // Leave three steps of space after a single hit, without another note.
    let short = song_of(reel(BEAT), |p| {
        p.reach(0, Reach::Slices(NonZeroU32::MIN))?.hold(0, 4)
    });
    let out = pulled(&short, BEAT, BEAT, 127);
    assert!(power(&out, STEP / 4..STEP / 2) > 1e-3);
    assert!(power(&out, 2 * STEP..BEAT) < 1e-9);

    // A one-step reverse pickup starts inside the second slice, not the
    // silent first one or the silent end of the reel.
    let pickup = reel_of(BEAT, |i| [if i / STEP == 1 { 0.5 } else { 0.0 }; 2]);
    let two = Reach::Slices(NonZeroU32::new(2).unwrap());
    let long = song_of(pickup, |p| p.reverse(0)?.reach(0, two));
    let out = render(&long, 2 * BEAT);
    assert!(power(&out, BEAT + STEP / 4..BEAT + STEP / 2) > 1e-3);
}

#[test]
fn reach_counts_chopped_lengths_from_the_borrowed_slice_and_clips_at_both_ends() {
    let r = reel(2 * BEAT);
    let two = Reach::Slices(NonZeroU32::new(2).unwrap());
    let all = Reach::Slices(NonZeroU32::MAX);
    // Borrowed slice 1 starts at 2; successive lengths are 1, 2, 1.
    // A fixed two-slice read ends at 5 even as a hold grows past it.
    for (slice, reach, steps, reverse, end) in [
        (1, Reach::Onward, 2, false, 8),
        (1, Reach::Onward, 2, true, 5),
        (1, Reach::Span, 1, false, 3),
        (1, Reach::Span, 1, true, 3),
        (1, Reach::Span, 3, false, 6),
        (1, Reach::Span, 3, true, 6),
        (1, two, 1, false, 5),
        (1, two, 1, true, 5),
        (1, two, 3, false, 5),
        (1, two, 3, true, 5),
        (1, all, 2, true, 6),  // ground runs out first
        (0, all, 2, false, 8), // reel runs out first
    ] {
        let mut s = SongBuilder::new(map());
        let strokes = (0..8).map(|i| (TapeBeat::sixteenths(i), i));
        let mut m = Material::given(&mut s, r.clone(), map(), strokes).unwrap();
        let cut = |a, b| {
            m.slice(TapeBeat::sixteenths(a), TapeBeat::sixteenths(b))
                .unwrap()
        };
        let ground = [cut(7, 8), cut(2, 3), cut(0, 2), cut(1, 2)];
        let mut p = m
            .straight(&ground, reach)
            .unwrap()
            .hold(0, steps)
            .unwrap()
            .take(0, slice)
            .unwrap();
        if reverse {
            p = p.reverse(0).unwrap();
        }
        m.write(&mut s, Beat::ZERO, sixteenths(1), &p).unwrap();
        let heard = m.heard();
        let mut cuts = m.cuts(&p);
        for play in &heard {
            let (at, steps, cut) = cuts.next().unwrap().unwrap();
            assert_eq!(sixteenths(i64::from(at)), play.at);
            assert_eq!((steps, cut), (play.steps, play.cut));
        }
        assert!(cuts.next().is_none());
        // The last play always reads the final slice, even after a long
        // fixed read elsewhere on the ground. Forward Onward alone runs on.
        if reach != Reach::Onward {
            assert_eq!(heard.last().unwrap().cut.span(), ground[3].span);
        }
        let first = &heard[0];
        assert_eq!(first.steps, steps);
        assert_eq!(first.label, ground[slice].label);
        assert_eq!(first.cut.span().from(), ground[slice].span.from());
        assert_eq!(first.cut.span().to(), TapeFrame((end * STEP) as u64));
    }
}

/// A choke group shares one gain. Three plays of a flat reel landing inside
/// one long attack never pass the reel's level; a straight run of plays (each
/// let go where the next of its group starts) is the reel unchanged after
/// the first attack; a play cutting another (a sine read from two phases)
/// steps no more than three times the sine's own step (with a hard attack it
/// jumps, and this fails); a gate of cells shorter than its ramps steps no
/// more than its cells allow; a play struck again lands each stroke on the
/// frame its closed form says.
#[test]
fn a_choke_group_hands_over_within_one_gain() {
    let flat = reel_of(4 * BEAT, |_| [0.8; 2]);
    let mut s = SongBuilder::new(map());
    let mut m = Material::<()>::given(&mut s, flat.clone(), map(), []).unwrap();
    let whole = m
        .slice(TapeBeat::ZERO, TapeBeat::new(Beat::whole(4)))
        .unwrap();
    let one = |attack: f32| {
        m.straight(std::slice::from_ref(&whole), Reach::Span)
            .and_then(|p| p.edges(0, Edges::new(attack, 0.003)?))
    };
    let (a, b, c) = (one(0.001).unwrap(), one(0.05).unwrap(), one(0.001).unwrap());
    let c_at = Beat::ratio(627, 500).unwrap();
    m.write(&mut s, Beat::whole(1), Beat::whole(2), &a).unwrap();
    m.write(&mut s, sixteenths(5), Beat::ratio(7, 4).unwrap(), &b)
        .unwrap();
    m.write(&mut s, c_at, Beat::whole(3).checked_sub(c_at).unwrap(), &c)
        .unwrap();
    s.output_pair(m.deck().pair(), [0, 1]);
    let out = render(&s.build().unwrap(), 4 * BEAT);
    let most = out.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    assert!(
        most <= 0.8 + 1e-4,
        "three plays inside one attack reach {most}"
    );

    // A play let go over 50 ms as the next of its group starts, that one a
    // 20 ms tape stop with a 30 ms attack: when the stop ends, its handoff
    // goes on (the play it took over from does not come back).
    let mut s = SongBuilder::new(map());
    let mut m = Material::<()>::given(&mut s, flat.clone(), map(), []).unwrap();
    let whole = m
        .slice(TapeBeat::ZERO, TapeBeat::new(Beat::whole(4)))
        .unwrap();
    let long = m
        .straight(std::slice::from_ref(&whole), Reach::Span)
        .unwrap();
    let long = long.edges(0, Edges::new(0.001, 0.05).unwrap()).unwrap();
    let stop = m
        .straight(std::slice::from_ref(&whole), Reach::Span)
        .unwrap();
    let stop = stop.edges(0, Edges::new(0.03, 0.003).unwrap()).unwrap();
    let stop = stop.brake(0, Brake::new(1.0).unwrap()).unwrap();
    m.write(&mut s, Beat::whole(1), Beat::whole(1), &long)
        .unwrap();
    m.write(&mut s, Beat::whole(2), Beat::ratio(1, 25).unwrap(), &stop)
        .unwrap();
    s.output_pair(m.deck().pair(), [0, 1]);
    let out = render(&s.build().unwrap(), 3 * BEAT);
    let jump = steepest(&out, 2 * BEAT..2 * BEAT + 4_000);
    assert!(
        jump < 0.01,
        "the cut before a short stop comes back: {jump}"
    );

    // A play reading onward to the reel's end, and one reversed to its
    // start: each falls inside the end it nears, no step at it.
    // (Each over its own play: the plays after it begin from silence.)
    let edge = |p: fn(Phrase<()>) -> Made, beats: usize| {
        let out = render(&song_of(flat.clone(), p), 6 * BEAT);
        steepest(&out, BEAT + 200..(1 + beats) * BEAT - 200)
    };
    let to_end = edge(|p| p.take(0, 12)?.hold(0, 8), 2);
    let to_start = edge(|p| p.hold(0, 4)?.reverse(0), 1);
    assert!(
        to_end < 0.01 && to_start < 0.01,
        "{to_end} at the end, {to_start} at the start"
    );

    let run = song_of(flat, Ok);
    let out = render(&run, 3 * BEAT);
    for i in BEAT + 100..2 * BEAT - 200 {
        assert!((out[2 * i] - 0.8).abs() < 1e-4, "frame {i}: {}", out[2 * i]);
    }

    let tone = sine(BEAT, 230.0, 0.5);
    let own = 0.5 * TAU * 230.0 / RATE as f32;
    // (Slice 1 starts a sixteenth in: 6,000 frames, three quarters of a turn on.)
    let soft = song_of(tone.clone(), |p| p.hold(0, 2)?.take(2, 1));
    let out = render(&soft, 2 * BEAT);
    let cut = BEAT + 2 * STEP;
    let step = steepest(&out, cut - 300..cut + 300);
    println!("choke: {:.2} times the sine's own step", step / own);
    assert!(step <= 3.0 * own, "the choke clicks");
    let hard = song_of(tone.clone(), |p| {
        p.hold(0, 2)?.take(2, 1)?.edges(2, Edges::HARD)
    });
    let out = render(&hard, 2 * BEAT);
    assert!(
        steepest(&out, cut - 300..cut + 300) > 3.0 * own,
        "the law cannot fail"
    );

    // (A 64th at 120 bpm is 375 frames: 32 cells of 11.7 frames, each ramp
    // half of one.)
    let mut s = SongBuilder::new(map());
    let mut m = Material::<()>::given(&mut s, tone, map(), []).unwrap();
    let whole = m
        .slice(TapeBeat::ZERO, TapeBeat::new(Beat::whole(1)))
        .unwrap();
    let gated = m.straight(&[whole], Reach::Span).unwrap();
    let gated = gated
        .gate(0, Gate::cells(32, 0xAAAA_AAAA).unwrap())
        .unwrap();
    m.write(&mut s, Beat::whole(1), Beat::parts::<64>(1), &gated)
        .unwrap();
    s.output_pair(m.deck().pair(), [0, 1]);
    let out = render(&s.build().unwrap(), 2 * BEAT);
    let cell = 375.0 / 32.0;
    let bound = 0.5 * std::f32::consts::PI / cell + own;
    let step = steepest(&out, BEAT..BEAT + 375);
    assert!(step <= bound, "a short gate jumps {step} past {bound}");

    let click = reel_of(BEAT, |i| [if i == 0 { 1.0 } else { 0.0 }; 2]);
    for strokes in [Strokes::even(7).unwrap(), Strokes::drill(9, 0.8).unwrap()] {
        let song = song_of(click.clone(), |p| {
            p.hold(0, 4)?.edges(0, Edges::HARD)?.strike(0, strokes, 0.0)
        });
        let out = render(&song, 3 * BEAT);
        let heard: Vec<usize> = (0..3 * BEAT).filter(|i| out[2 * i] != 0.0).collect();
        let want: Vec<usize> = (0..strokes.count())
            .map(|k| BEAT + strokes.start(k, BEAT as u64) as usize)
            .collect();
        assert_eq!(heard, want, "{strokes:?}");
    }
}

/// An aligned cloud stretching a 440 Hz tone four times keeps its pitch
/// within 3 cents and its level within 3 dB (unaligned, it does not).
#[test]
fn a_stretch_in_grains_keeps_its_pitch() {
    let tone = sine(4 * BEAT, 440.0, 0.5);
    let quarter = Bends::new(&[(0.0, 0.25)]).unwrap();
    let song = song_of(tone, |p| {
        p.hold(0, 16)?.grains(0, Cloud::STRETCH)?.bend(0, quarter)
    });
    let out = render(&song, 5 * BEAT);
    let body = BEAT + BEAT / 2..5 * BEAT - BEAT / 2;
    let hz = pitch(&out, body.clone());
    let windows: Vec<f64> = (body.start..body.end - 4_800)
        .step_by(4_800)
        .map(|a| power(&out, a..a + 4_800))
        .collect();
    let lo = windows.iter().copied().fold(f64::MAX, f64::min);
    let hi = windows.iter().copied().fold(0.0, f64::max);
    let swing = 10.0 * (hi / lo).log10();
    println!("stretch: {hz:.2} Hz, level swings {swing:.2} dB");
    assert!(cents(hz, 440.0).abs() < 3.0, "{hz:.2} Hz");
    assert!(swing < 3.0, "level swings {swing:.2} dB");

    // An unsprayed, unaligned cloud of 48 grains whose grains all read one
    // wave is as loud as its material, not 5.7 times it.
    let flat = reel_of(4 * BEAT, |_| [0.5; 2]);
    let dense = Cloud::new(0.12, 400.0, 0.0, 0.0, false).unwrap();
    let song = song_of(flat, |p| p.hold(0, 16)?.grains(0, dense));
    let out = render(&song, 5 * BEAT);
    let most = out.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    assert!(most <= 0.5 * 1.01, "a dense cloud reaches {most}");
}

/// A play struck late (a seek into it at several ages) is that play at its
/// age, sample for sample, in every motion: straight, bent, glided,
/// braked, reversed, drilled and falling, gated, in a sprayed cloud, and
/// scrubbed by a constant. A bend that runs past its stretch's end and turns
/// back into it sounds again when it is back, from its start and entered
/// late alike.
#[test]
fn a_play_entered_late_is_that_play_at_its_age() {
    let r = reel(4 * BEAT);
    let scratch = Bends::new(&[(0.0, 1.0), (0.5, -0.5), (1.0, 2.0)]).unwrap();
    let dive = Glide::new(&[(0.0, 0.0), (0.6, -12.0), (1.0, 5.0)]).unwrap();
    let wide = Cloud::new(0.18, 60.0, 0.02, 0.0, false).unwrap();
    type Motion = fn(Phrase<()>, Bends, Glide, Cloud) -> Made;
    let motions: [Motion; 9] = [
        |p, _, _, _| Ok(p),
        |p, b, _, _| p.bend(0, b),
        |p, _, g, _| p.glide(0, g),
        |p, _, _, _| p.brake(0, Brake::new(2.0)?),
        |p, _, _, _| p.reverse(0),
        |p, _, _, _| p.strike(0, Strokes::drill(12, 0.85)?, -0.5),
        |p, _, _, _| p.gate(0, Gate::cells(16, 0x5A5A)?),
        |p, _, _, c| p.grains(0, c),
        |p, _, _, _| Ok(p),
    ];
    for (m, motion) in motions.iter().enumerate() {
        let built = builder_of(
            r.clone(),
            |p| motion(p.hold(0, 8)?, scratch, dive, wide),
            |s, mat| {
                if m == 8 {
                    s.bind(
                        mat.deck(),
                        crate::tape::Deck::SCRUB,
                        Curve::<Seconds>::constant(0.01),
                    );
                }
            },
        );
        let song = built.build().unwrap();
        let whole = render(&song, 3 * BEAT + 2_000);
        for age in [1_000, 7_777, 20_000, 47_000] {
            let from = BEAT + age;
            let late = pulled(&song, from, 1_000, 199);
            assert!(
                late == whole[2 * from..2 * (from + 1_000)],
                "motion {m} entered at {age}"
            );
        }
    }
    let out_and_back = Bends::new(&[(0.0, 4.0), (0.35, 4.0), (0.4, -4.0), (1.0, 1.0)]).unwrap();
    let song = song_of(reel(BEAT), |p| p.hold(0, 4)?.bend(0, out_and_back));
    let whole = render(&song, 3 * BEAT);
    let back = BEAT + 18_000..BEAT + 21_000;
    assert!(
        power(&whole, back.clone()) > 1e-4,
        "silent after coming back"
    );
    let late = pulled(&song, back.start, back.len(), 64);
    assert!(
        late == whole[2 * back.start..2 * back.end],
        "entered after coming back"
    );
}

/// An aligned cloud entered late, a hundred grains into its stroke, decides
/// only the grains sounding where it lands: in its first 50 ms it is within
/// 3 dB of the play heard from its start, steps no more than three times the
/// tone's own step, and is within 15 cents of it. (The landing's work is
/// printed: the bound is in the report.)
#[test]
fn an_aligned_cloud_entered_late_is_bounded() {
    let tone = sine(3 * RATE as usize, 440.0, 0.5);
    let quarter = Bends::new(&[(0.0, 0.25)]).unwrap();
    let mut s = SongBuilder::new(map());
    let mut m = Material::<()>::given(&mut s, tone, map(), []).unwrap();
    let whole = m
        .slice(TapeBeat::ZERO, TapeBeat::new(Beat::whole(6)))
        .unwrap();
    let p = m
        .straight(&[whole], Reach::Span)
        .unwrap()
        .grains(0, Cloud::STRETCH)
        .unwrap();
    let p = p.bend(0, quarter).unwrap();
    m.write(&mut s, Beat::whole(1), Beat::whole(16), &p)
        .unwrap();
    s.output_pair(m.deck().pair(), [0, 1]);
    let song = s.build().unwrap();
    let from = BEAT + 160_000;
    let whole = render(&song, from + 4_000);
    let config = crate::mixer::Config {
        rate: RATE,
        ..crate::mixer::Config::default()
    };
    let (mut host, engine) = crate::mixer::Host::new(&config).unwrap();
    host.seek_at(&song, EngineFrame(0), SongFrame(from as u64))
        .unwrap();
    let mut r = crate::mixer::Render::new(engine);
    let mut late = vec![0.0; 2 * 4_000];
    let (first, rest) = late.split_at_mut(2 * 64);
    let t = web_time::Instant::now();
    r.pull(first, 2);
    println!(
        "aligned landing: {:.0} us for its first quantum",
        t.elapsed().as_secs_f64() * 1e6
    );
    r.pull(rest, 2);
    let early = 0..2_400;
    let level =
        10.0 * (power(&late, early.clone()) / power(&whole[2 * from..], early.clone())).log10();
    let own = 0.5 * TAU * 440.0 / RATE as f32;
    let step = steepest(&late, 0..2_400);
    let off = cents(
        pitch(&late, early.clone()),
        pitch(&whole[2 * from..], early),
    );
    println!(
        "aligned late entry: {level:.2} dB, {:.2} x step, {off:.2} cents",
        step / own
    );
    assert!(level.abs() < 3.0 && step <= 3.0 * own && off.abs() < 15.0);
}

/// With tape in the graph (two decks, straight and in grains): the same
/// twice, the same at every caller buffer size, no allocation, and a plan
/// swapped for an equal one, or for one that adds layers, changes nothing it
/// need not. A capture of a song with decks, and a capture of that, keep
/// their length to the frame.
#[test]
fn the_engine_laws_hold_with_tape_in_the_graph() {
    let mut s = SongBuilder::new(map());
    let mut a = Material::<()>::given(&mut s, reel(BEAT), map(), []).unwrap();
    let ga = a.grid(TapeBeat::sixteenths(1)).unwrap();
    let pa = a.straight(&ga, Reach::Onward).unwrap();
    a.write(&mut s, Beat::whole(1), sixteenths(1), &pa).unwrap();
    let mut b = Material::<()>::given(&mut s, reel(BEAT), map(), []).unwrap();
    let gb = b.grid(TapeBeat::sixteenths(1)).unwrap();
    // (Two beats of silence first: the deck is dormant.)
    let pb = b.straight(&gb, Reach::Onward).unwrap();
    b.write(&mut s, Beat::whole(4), sixteenths(1), &pb).unwrap();
    let cloud = b.straight(&gb, Reach::Onward).unwrap().hold(0, 4).unwrap();
    let cloud = cloud.grains(0, Cloud::STRETCH).unwrap();
    b.write(&mut s, Beat::whole(7), sixteenths(1), &cloud)
        .unwrap();
    for d in [a.deck().pair(), b.deck().pair()] {
        s.output_pair(d, [0, 1]);
    }
    let song = s.build().unwrap();
    let frames = 9 * BEAT;
    let whole = render(&song, frames);
    assert!(whole.iter().all(|x| x.is_finite()));
    assert!(whole == render(&song, frames), "twice");
    for size in [1, 64, 199, 256, 1_000] {
        assert!(pulled(&song, 0, frames, size) == whole, "buffers of {size}");
    }
    for k in [1, 4, 7] {
        let heard = power(&whole, k * BEAT + 200..(k + 1) * BEAT - 200);
        assert!(heard > 1e-3, "nothing sounds in beat {k}");
    }

    // An equal plan landed part way, then one adding a hundred layers of the
    // reel at once (more plays than its old least pool of 64).
    let mut e = song.edit();
    for _ in 0..100 {
        let layer = b
            .straight(&gb[..1], Reach::Onward)
            .unwrap()
            .layer(0)
            .unwrap();
        b.write(&mut e, Beat::whole(4), Beat::parts::<128>(1), &layer)
            .unwrap();
    }
    let grown = e.build().unwrap();
    for (next, what) in [
        (&song, "a no-op swap"),
        (&grown, "a swap adding a hundred layers"),
    ] {
        let config = crate::mixer::Config {
            rate: RATE,
            ..crate::mixer::Config::default()
        };
        let (mut host, engine) = crate::mixer::Host::new(&config).unwrap();
        host.seek_at(&song, EngineFrame(0), SongFrame(0)).unwrap();
        let mut r = crate::mixer::Render::new(engine);
        let mut swapped = vec![0.0; frames * 2];
        let (first, rest) = swapped.split_at_mut(2 * 3 * BEAT);
        r.pull(first, 2);
        let at = EngineFrame(3 * BEAT as u64 + 64);
        host.continue_at(&next.edit().build().unwrap(), at).unwrap();
        r.pull(rest, 2);
        let want = render(next, frames);
        assert!(swapped[2 * 4 * BEAT..] == want[2 * 4 * BEAT..], "{what}");
    }

    let at = |from, to| Capture {
        from,
        to,
        tail: Beat::ZERO,
        tap: Tap::Master,
    };
    let taken = capture(&song, at(Beat::whole(6), Beat::whole(8))).unwrap();
    assert_eq!(taken.reel().frames(), 2 * BEAT as u64);
    let once = song_of(taken.reel().clone(), Ok);
    let twice = capture(&once, at(Beat::whole(1), Beat::whole(3))).unwrap();
    assert_eq!(twice.reel().frames(), 2 * BEAT as u64);
    let [l, r] = twice.reel().channels();
    assert!(l.iter().chain(&r).all(|x| x.is_finite()));
}

/// A play's own values reach it alone: a gain curve on one of two plays
/// sounding together scales that one, and leaves the other as it was. Each
/// port moves the sound as its read time says: a moving source on `PITCH`
/// (read at the strike) is refused at build, and a constant one transposes;
/// two rides of `GAIN` equal at the strike and apart after sound alike, then
/// apart; a constant `SCRUB` moves where the head reads by its frames, and a
/// scrub that runs the head out of its stretch and back sounds again when
/// back; `GRAIN_PITCH` moves a grain play's pitch.
#[test]
fn a_play_s_own_values_reach_it_alone() {
    let r = reel(BEAT);
    let both = |second: Option<f32>| {
        let mut s = SongBuilder::new(map());
        let mut m = Material::<()>::given(&mut s, r.clone(), map(), []).unwrap();
        let grid = m.grid(TapeBeat::sixteenths(1)).unwrap();
        let first = m
            .straight(&grid, Reach::Onward)
            .unwrap()
            .hold(0, 4)
            .unwrap()
            .layer(0)
            .unwrap();
        m.write(&mut s, Beat::whole(1), sixteenths(1), &first)
            .unwrap();
        if let Some(db) = second {
            let p = m
                .straight(&grid, Reach::Onward)
                .unwrap()
                .take(0, 2)
                .unwrap();
            let p = p.hold(0, 4).unwrap().layer(0).unwrap();
            let p = p.gain(0, Curve::constant(db)).unwrap();
            m.write(&mut s, Beat::whole(1), sixteenths(1), &p).unwrap();
        }
        s.output_pair(m.deck().pair(), [0, 1]);
        render(&s.build().unwrap(), 3 * BEAT)
    };
    let (alone, plain, quiet) = (both(None), both(Some(0.0)), both(Some(-20.0)));
    for i in 2 * BEAT..3 * BEAT - 400 {
        let (a, p, q) = (alone[i], plain[i], quiet[i]);
        assert!(((q - a) - 0.1 * (p - a)).abs() < 1e-5, "frame {i}");
    }

    let mut s = SongBuilder::new(map());
    let m = Material::<()>::given(&mut s, r.clone(), map(), []).unwrap();
    let moving = Curve::new([(Beat::ZERO, 0.0), (Beat::whole(1), 5.0)]);
    s.bind(m.deck(), Deck::PITCH, moving);
    assert!(matches!(s.build(), Err(BuildError::ReadAtStrike { .. })));

    let bound = |reel: Arc<Reel>, f: &dyn Fn(&mut SongBuilder, &Material<()>), grains: bool| {
        let s = builder_of(
            reel,
            |p| {
                let p = p.hold(0, 4)?.edges(0, Edges::HARD)?;
                if grains {
                    p.grains(0, Cloud::STRETCH)
                } else {
                    Ok(p)
                }
            },
            |s, m| f(s, m),
        );
        render(&s.build().unwrap(), 3 * BEAT)
    };
    let tone = sine(BEAT, 220.0, 0.5);
    let up = bound(
        tone.clone(),
        &|s, m| s.bind(m.deck(), Deck::PITCH, Curve::<Semitones>::constant(12.0)),
        false,
    );
    let body = BEAT + 2_000..BEAT + 10_000;
    assert!(cents(pitch(&up, body.clone()), 440.0).abs() < 3.0, "PITCH");
    let read = bound(
        sine(2 * BEAT, 220.0, 0.5),
        &|s, m| {
            s.bind(
                m.deck(),
                Deck::GRAIN_PITCH,
                Curve::<Semitones>::constant(12.0),
            )
        },
        true,
    );
    assert!(cents(pitch(&read, body), 440.0).abs() < 5.0, "GRAIN_PITCH");

    let rides = |to: f32| {
        bound(
            r.clone(),
            &move |s, m| {
                let ride = [
                    (Beat::whole(1), 0.0),
                    (Beat::parts::<2>(3), 0.0),
                    (Beat::whole(2), to),
                ];
                let ride = Curve::<Db>::new(ride);
                s.bind(m.deck(), Deck::GAIN, ride)
            },
            false,
        )
    };
    let (flat, falling) = (rides(0.0), rides(-12.0));
    // (Both hold 0 dB to beat 1.5: alike there, apart after.)
    let at = |o: &[f32], f: usize| o[2 * f..2 * (f + 200)].to_vec();
    assert!(at(&flat, BEAT) == at(&falling, BEAT), "alike at the strike");
    assert!(
        at(&flat, BEAT + 20_000) != at(&falling, BEAT + 20_000),
        "apart after"
    );

    let click = reel_of(BEAT, |i| [if i == 5_000 { 1.0 } else { 0.0 }; 2]);
    // (A 64th of a second: 750 frames, a whole number of them.)
    let shifted = bound(
        click,
        &|s, m| s.bind(m.deck(), Deck::SCRUB, Curve::<Seconds>::constant(0.015_625)),
        false,
    );
    let heard: Vec<usize> = (0..3 * BEAT).filter(|i| shifted[2 * i] != 0.0).collect();
    assert_eq!(heard, vec![BEAT + 5_000 - 750], "SCRUB");
    let away = bound(
        r.clone(),
        &|s, m| {
            let ride = [
                (Beat::whole(1), 0.0),
                (Beat::parts::<8>(10), 0.6),
                (Beat::parts::<4>(7), 0.0),
            ];
            s.bind(m.deck(), Deck::SCRUB, Curve::<Seconds>::new(ride))
        },
        false,
    );
    let back = BEAT + 21_000..BEAT + 23_000;
    assert!(
        power(&away, back) > 1e-4,
        "a scrub out and back kills the play"
    );
}

/// A play's `Off` arriving after a later play of its group has taken its
/// gain (a stale command) changes nothing, while that later play sounds
/// across it: once the handoff is done, the same as a play let go where the
/// next began.
#[test]
fn a_stale_off_is_nothing() {
    let r = reel(2 * BEAT);
    let with = |held: u32| {
        let mut s = SongBuilder::new(map());
        let mut m = Material::<()>::given(&mut s, r.clone(), map(), []).unwrap();
        let grid = m.grid(TapeBeat::sixteenths(1)).unwrap();
        let first = m
            .straight(&grid[..held as usize], Reach::Onward)
            .unwrap()
            .hold(0, held)
            .unwrap();
        let next = m
            .straight(&grid[1..7], Reach::Onward)
            .unwrap()
            .hold(0, 6)
            .unwrap();
        m.write(&mut s, Beat::whole(1), sixteenths(1), &first)
            .unwrap();
        m.write(&mut s, sixteenths(6), sixteenths(1), &next)
            .unwrap();
        s.output_pair(m.deck().pair(), [0, 1]);
        render(&s.build().unwrap(), 3 * BEAT)
    };
    let (stale, clean) = (with(6), with(2));
    let off = BEAT + 6 * STEP;
    assert!(
        power(&stale, off - 300..off + 300) > 1e-4,
        "the next play sounds across it"
    );
    let after = BEAT + 2 * STEP + 400;
    assert!(stale[2 * after..] == clean[2 * after..]);
}

/// What cannot play is refused, by name, and a refusal leaves nothing
/// behind: a stretch outside its reel, a play addressed at a step where
/// none starts, a slice the ground does not have, a hold that would split a
/// play, slices of another material, strokes, gates, edges, clouds, brakes
/// and pitches out of range, a play faster than a head reads, strokes on one
/// frame, a play of material not yet recorded when it starts, a play cut for
/// good by a shorter one of its group, a grid finer than a frame, a capture
/// tapping what the song does not have. A refused recording adds no deck;
/// the same song built twice (sprayed grains and all) is the same song.
#[test]
fn what_cannot_play_is_refused_by_name() {
    let r = reel(BEAT);
    let past = r.span(TapeFrame(10), TapeFrame(BEAT as u64 + 1));
    assert!(matches!(past, Err(TapeError::Outside { .. })));
    let mut s = SongBuilder::new(map());
    let mut a = Material::<()>::given(&mut s, r.clone(), map(), []).unwrap();
    let b = Material::<()>::given(&mut s, r.clone(), map(), []).unwrap();
    let ga = a.grid(TapeBeat::sixteenths(1)).unwrap();
    let gb = b.grid(TapeBeat::sixteenths(1)).unwrap();
    let p = a.straight(&ga, Reach::Onward).unwrap();
    assert_eq!(p.clone().take(1, 9), Err(TapeError::NoSlice { slice: 9 }));
    assert_eq!(p.clone().reverse(9), Err(TapeError::NoPlayAt { step: 9 }));
    let held = p.clone().hold(1, 2).unwrap();
    assert_eq!(
        held.clone().reverse(2),
        Err(TapeError::NoPlayAt { step: 2 })
    );
    assert_eq!(
        p.clone().hold(0, 2).unwrap().hold(1, 1),
        Err(TapeError::NoPlayAt { step: 1 })
    );
    assert_eq!(held.hold(0, 2), Err(TapeError::HoldSplits { step: 0 }));
    assert_eq!(p.clone().hold(2, 3), Err(TapeError::HoldSplits { step: 2 }));
    assert_eq!(
        a.straight(&gb, Reach::Onward).map(|_| ()),
        Err(TapeError::OtherReel)
    );
    assert_eq!(Strokes::even(0), Err(TapeError::BadStrokes));
    assert_eq!(Strokes::drill(4, 2.0), Err(TapeError::BadStrokes));
    assert_eq!(Gate::cells(0, 1), Err(TapeError::BadGate));
    assert_eq!(Edges::new(0.2, 0.0), Err(TapeError::BadEdges));
    assert_eq!(
        Cloud::new(0.5, 400.0, 0.0, 0.0, false),
        Err(TapeError::BadCloud)
    );
    assert_eq!(Brake::new(f32::NAN), Err(TapeError::BadSpeed));
    assert_eq!(p.clone().pitch(0, 100.0), Err(TapeError::BadPitch));
    let all = Strokes::even(64).unwrap();
    assert_eq!(p.clone().strike(0, all, 1.0), Err(TapeError::BadPitch));
    let fast = p.clone().pitch(0, 40.0).unwrap();
    let refused = a.write(&mut s, Beat::whole(1), sixteenths(1), &fast);
    assert!(
        matches!(refused, Err(TapeError::TooFast { .. })),
        "{refused:?}"
    );
    let dense = p
        .clone()
        .strike(0, Strokes::drill(64, 0.3).unwrap(), 0.0)
        .unwrap();
    let collide = a.write(&mut s, Beat::whole(1), sixteenths(1), &dense);
    assert!(
        matches!(collide, Err(TapeError::StrokesCollide { .. })),
        "{collide:?}"
    );
    let long = a.straight(&ga, Reach::Onward).unwrap().hold(0, 4).unwrap();
    let short = a.straight(&ga[1..2], Reach::Onward).unwrap();
    a.write(&mut s, Beat::whole(1), sixteenths(1), &long)
        .unwrap();
    let choked = a.write(&mut s, sixteenths(5), sixteenths(1), &short);
    assert!(
        matches!(choked, Err(TapeError::ChokedLonger { .. })),
        "{choked:?}"
    );
    // (A step of no length, one backwards, a hold of none; a pitch moved
    // past MOST_PITCH on a stroke after it was struck; four strokes of a
    // drill on 20 frames, the last on its end.)
    let one_play = a.straight(&ga[..1], Reach::Onward).unwrap();
    for bad in [Beat::ZERO, Beat::whole(-1)] {
        let w = a.write(&mut s, Beat::whole(1), bad, &one_play);
        assert_eq!(w, Err(TapeError::BadClock), "a step of {bad:?}");
    }
    assert_eq!(
        one_play.clone().hold(0, 0),
        Err(TapeError::HoldSplits { step: 0 })
    );
    let struck = one_play
        .clone()
        .strike(0, Strokes::even(8).unwrap(), 6.0)
        .unwrap();
    assert_eq!(struck.pitch(0, 7.0), Err(TapeError::BadPitch));
    let four = one_play
        .clone()
        .strike(0, Strokes::drill(4, 0.3).unwrap(), 0.0)
        .unwrap();
    let ends = a.write(
        &mut s,
        Beat::whole(1),
        Beat::ratio(1, 1_200).unwrap(),
        &four,
    );
    assert!(
        matches!(ends, Err(TapeError::StrokesCollide { .. })),
        "{ends:?}"
    );
    // (Two songs built apart, each with a deck first: one's slices and its
    // builder are not the other's.)
    let mut apart = SongBuilder::new(map());
    let other = Material::<()>::given(&mut apart, r.clone(), map(), []).unwrap();
    let theirs = other.grid(TapeBeat::sixteenths(1)).unwrap();
    assert_eq!(
        a.straight(&theirs, Reach::Onward).map(|_| ()),
        Err(TapeError::OtherReel)
    );
    assert_eq!(
        other.cuts(&one_play).next(),
        Some(Err(TapeError::OtherReel))
    );
    let into = a.write(&mut apart, Beat::whole(1), sixteenths(1), &one_play);
    assert_eq!(into, Err(TapeError::OtherSong));
    let fine = a.grid(TapeBeat::new(Beat::ratio(1, 100_000).unwrap()));
    assert_eq!(fine.map(|_| ()), Err(TapeError::GridTooFine));
    // (A deck of a song with two, tapped on a song with one.)
    let song = s.build().unwrap();
    let mut one_deck = SongBuilder::new(map());
    Material::<()>::given(&mut one_deck, r.clone(), map(), []).unwrap();
    let tap = Capture {
        from: Beat::ZERO,
        to: Beat::whole(1),
        tail: Beat::ZERO,
        tap: Tap::Node(b.deck().pair()),
    };
    assert!(song.graph().nodes.len() >= 2);
    let tapped = capture(&one_deck.build().unwrap(), tap).map(|_| ());
    assert_eq!(tapped, Err(TapeError::Tap));

    let nodes = |s: SongBuilder| s.build().unwrap().graph().nodes.len();
    let mut s = SongBuilder::new(map());
    let past_it = [(TapeBeat::new(Beat::whole(9)), ())];
    let refused = Material::given(&mut s, r.clone(), map(), past_it);
    assert!(matches!(refused, Err(TapeError::Outside { .. })));
    assert_eq!(nodes(s), 0, "refused material left a deck");

    let sprayed = || {
        song_of(reel(2 * BEAT), |p| {
            p.hold(0, 8)?
                .grains(0, Cloud::new(0.18, 60.0, 0.05, 0.0, false)?)
        })
    };
    let first = render(&sprayed(), 3 * BEAT);
    let _unrelated = Material::<()>::given(&mut SongBuilder::new(map()), r, map(), []);
    assert!(
        first == render(&sprayed(), 3 * BEAT),
        "the same song built twice"
    );
}

/// What a play sounds is said, as the song plays it: held over four
/// sixteenths of struck material it sounds their four strokes, each where
/// it is heard and named; a play at no velocity, or gated shut, sounds
/// none; a stroke is put on its beat through the song's map (a tempo change
/// inside the play and all); and a play cut by a later play of its group
/// sounds nothing after that play starts, whichever was written first.
#[test]
fn heard_says_the_strokes_a_play_sounds() {
    let r = reel(2 * BEAT);
    let names = [3u8, 1, 2, 1];
    let struck = (0..4).map(|k| (TapeBeat::sixteenths(k), names[k as usize]));
    let mut s = SongBuilder::new(map());
    let mut m = Material::given(&mut s, r.clone(), map(), struck).unwrap();
    let grid = m.grid(TapeBeat::sixteenths(1)).unwrap();
    let held = m
        .straight(&grid[..4], Reach::Onward)
        .unwrap()
        .hold(0, 4)
        .unwrap();
    m.write(&mut s, Beat::whole(1), sixteenths(1), &held)
        .unwrap();
    let quiet = m
        .straight(&grid[..4], Reach::Onward)
        .unwrap()
        .velocity(0, 0.0)
        .unwrap();
    let shut = quiet.clone().velocity(0, 1.0).unwrap();
    let shut = shut.gate(1, Gate::cells(2, 0).unwrap()).unwrap();
    m.write(&mut s, Beat::whole(3), sixteenths(1), &quiet)
        .unwrap();
    m.write(&mut s, Beat::whole(5), sixteenths(1), &shut)
        .unwrap();
    let heard = m.heard();
    let sounds = |h: Option<&crate::tape::Heard<u8>>| -> Vec<(Beat, u8)> {
        h.map(|h| h.sounds.iter().map(|k| (k.at, k.label)).collect())
            .unwrap_or_default()
    };
    let want: Vec<(Beat, u8)> = (0..4)
        .map(|k| (sixteenths(4 + k), names[k as usize]))
        .collect();
    assert_eq!(sounds(heard.first()), want);
    assert!(!heard.get(1).is_some_and(|h| h.sounds()), "at no velocity");
    assert!(!heard.get(6).is_some_and(|h| h.sounds()), "gated shut");

    // (120 bpm to beat 2, then 60: a stroke 1.5 beats into the reel is
    // heard 36,000 frames on: 1 beat at 120 and a quarter at 60.)
    let slowing = TempoMap::anchored(
        RATE,
        (Beat::ZERO, SongFrame(0)),
        &[
            (Beat::ZERO, Tempo::hold(120_000).unwrap()),
            (Beat::whole(2), Tempo::hold(60_000).unwrap()),
        ],
    )
    .unwrap();
    let mut s = SongBuilder::new(slowing);
    let late = [(TapeBeat::new(Beat::parts::<2>(3)), 7u8)];
    let mut m = Material::given(&mut s, r.clone(), map(), late).unwrap();
    let whole = m
        .slice(TapeBeat::ZERO, TapeBeat::new(Beat::whole(2)))
        .unwrap();
    let p = m.straight(&[whole], Reach::Span).unwrap();
    m.write(&mut s, Beat::whole(1), Beat::whole(2), &p).unwrap();
    let at: Vec<Beat> = m
        .heard()
        .iter()
        .flat_map(|h| &h.sounds)
        .map(|k| k.at)
        .collect();
    assert_eq!(at, vec![Beat::parts::<4>(9)], "through the map");

    // (A holds four sixteenths; B, of its group, starts after two of them.)
    let mut s = SongBuilder::new(map());
    let struck = (0..4).map(|k| (TapeBeat::sixteenths(k), names[k as usize]));
    let mut m = Material::given(&mut s, r, map(), struck).unwrap();
    let grid = m.grid(TapeBeat::sixteenths(1)).unwrap();
    let a = m
        .straight(&grid[..4], Reach::Onward)
        .unwrap()
        .hold(0, 4)
        .unwrap();
    let b = m
        .straight(&grid[..4], Reach::Onward)
        .unwrap()
        .hold(0, 4)
        .unwrap();
    m.write(&mut s, Beat::whole(1), sixteenths(1), &a).unwrap();
    m.write(&mut s, sixteenths(6), sixteenths(1), &b).unwrap();
    assert_eq!(
        m.heard().first().map(|h| h.sounds.len()),
        Some(2),
        "cut by B"
    );
}

/// A capture keeps its song's clock and its tail: material captured across
/// a tempo change (120 to 60 bpm) is cut where its beats were, its reel
/// runs on by its tail past its last slice, and its strokes fall on their
/// frames.
#[test]
fn a_capture_keeps_its_clock_and_tail() {
    let slow = TempoMap::anchored(
        RATE,
        (Beat::ZERO, SongFrame(0)),
        &[
            (Beat::ZERO, Tempo::hold(120_000).unwrap()),
            (Beat::whole(4), Tempo::hold(60_000).unwrap()),
        ],
    )
    .unwrap();
    let mut sub = SongBuilder::new(slow);
    let mut m = Material::<()>::given(&mut sub, reel(BEAT), map(), []).unwrap();
    let g = m.grid(TapeBeat::sixteenths(1)).unwrap();
    let p = m.straight(&g, Reach::Onward).unwrap();
    m.write(&mut sub, Beat::whole(2), sixteenths(1), &p)
        .unwrap();
    sub.output_pair(m.deck().pair(), [0, 1]);
    let sub = sub.build().unwrap();
    let taken = capture(
        &sub,
        Capture {
            from: Beat::whole(2),
            to: Beat::whole(6),
            tail: Beat::whole(1),
            tap: Tap::Node(m.deck().pair()),
        },
    )
    .unwrap();
    assert_eq!(taken.reel().frames(), 192_000, "with its tail");
    let mut s = SongBuilder::new(map());
    let struck = [0, 2, 3].map(|b| (TapeBeat::new(Beat::whole(b)), ()));
    let c = Material::captured(&mut s, &taken, struck).unwrap();
    assert_eq!(
        c.frame(TapeBeat::new(Beat::whole(3))).unwrap(),
        TapeFrame(96_000)
    );
    let beats = c.grid(TapeBeat::new(Beat::whole(1))).unwrap();
    let starts: Vec<u64> = beats.iter().map(|s| s.span.from().0).collect();
    assert_eq!(starts, vec![0, 24_000, 48_000, 96_000]);
    assert_eq!(beats.last().map(|s| s.span.to().0), Some(192_000));

    // A loop over the first two beats, beside a tempo change at beat 2: a
    // capture across the turn is of the score, as if there were no loop.
    let mut looping = sub.edit();
    looping.looped(Beat::ZERO, Beat::whole(2), crate::song::Turn::Restrike);
    let looping = looping.build().unwrap();
    let span = Capture {
        from: Beat::whole(1),
        to: Beat::whole(5),
        tail: Beat::ZERO,
        tap: Tap::Master,
    };
    let (with, without) = (
        capture(&looping, span).unwrap(),
        capture(&sub, span).unwrap(),
    );
    assert!(
        with.reel().channels() == without.reel().channels(),
        "the loop played"
    );
}

/// A cloud comes in under its grains' windows, and what is struck at a
/// stroke's head is windowed away; a struck cloud is at its level from
/// each stroke's first frames. No cloud is struck unless it is asked to
/// be, and once a stroke's first grains overlap the two are the same
/// sample for sample.
#[test]
fn a_struck_cloud_is_at_its_level_from_a_stroke_s_first_frames() {
    let cloud = Cloud::new(0.035, 4.0 / 0.035, 0.0, 0.0, true).unwrap();
    assert!(!cloud.opens() && !Cloud::STRETCH.opens() && !Cloud::SMEAR.opens());
    assert!(cloud.struck().opens() && cloud.struck().pitched(3.0).unwrap().opens());
    assert!(!cloud.pitched(3.0).unwrap().opens());
    // (A level held on the reel, struck four times over two beats.)
    let play = |c: Cloud| {
        let flat = reel_of(4 * BEAT, |_| [0.5; 2]);
        let strokes = Strokes::even(4).unwrap();
        let song = song_of(flat, |p| {
            p.hold(0, 8)?.strike(0, strokes, 0.0)?.grains(0, c)
        });
        render(&song, 4 * BEAT)
    };
    let (shut, open) = (play(cloud), play(cloud.struck()));
    let ms = |t: usize| t * RATE as usize / 1000;
    for k in 0..4 {
        let at = BEAT + k * BEAT / 2;
        for i in at + ms(2)..at + ms(30) {
            assert!(
                (open[2 * i] - 0.5).abs() < 0.01,
                "stroke {k}, frame {}: {}",
                i - at,
                open[2 * i]
            );
        }
        // (Two milliseconds in, the cloud that is not struck is 30 dB down.)
        assert!(
            shut[2 * (at + ms(2))].abs() < 0.02,
            "{}",
            shut[2 * (at + ms(2))]
        );
        for i in at + ms(40)..at + ms(200) {
            assert_eq!(open[2 * i], shut[2 * i], "stroke {k}, frame {}", i - at);
        }
    }
}

/// A struck cloud's first grain of a stroke reads from the stroke's head,
/// however far the cloud sprays its grains: what is struck there is heard
/// on the stroke, not milliseconds into it, nor skipped. A reel that
/// climbs, struck four times in a cloud sprayed by 4 ms: two milliseconds
/// into each stroke the deck reads the reel two milliseconds past the
/// slice's head (4 ms of spray would read it 0.002 off).
#[test]
fn a_struck_cloud_starts_each_stroke_on_its_head() {
    let frames = 4 * BEAT;
    let cloud = Cloud::new(0.035, 4.0 / 0.035, 0.004, 0.0, true)
        .unwrap()
        .struck();
    let climbing = reel_of(frames, |i| [i as f32 / frames as f32; 2]);
    let strokes = Strokes::even(4).unwrap();
    let song = song_of(climbing, |p| {
        p.hold(4, 8)?.strike(4, strokes, 0.0)?.grains(4, cloud)
    });
    let out = render(&song, 4 * BEAT);
    let in_ms = 2 * RATE as usize / 1000;
    let want = (4 * STEP + in_ms) as f32 / frames as f32;
    for k in 0..4 {
        let at = BEAT + 4 * STEP + k * BEAT / 2 + in_ms;
        assert!(
            (out[2 * at] - want).abs() < 0.0004,
            "stroke {k}: {} for {want}",
            out[2 * at]
        );
    }
}

/// A grain reads on from where it started for its whole length, whatever
/// the play's stretch: a cloud that is not struck sounds what follows the
/// stretch on the reel through its last grains. A struck cloud's grains
/// are held to the stretch. A reel silent for four sixteenths and a loud
/// tone after them, those four played in grains an octave up (so that a
/// grain reads faster than the head crosses, as on a deck fitted to a
/// song slower than its take wants) and the rest rested: not
/// struck, the tone is heard before the fifth sixteenth (over a tenth of
/// it); struck, nothing is (50 dB under it).
#[test]
fn a_struck_cloud_s_grains_stay_inside_the_stretch() {
    let tau = std::f64::consts::TAU;
    let loud = |i: usize| (0.5 * (i as f64 * 440.0 / f64::from(RATE) * tau).sin()) as f32;
    let cloud = Cloud::new(0.035, 4.0 / 0.035, 0.004, 12.0, true).unwrap();
    let play = |c: Cloud| {
        let reel = reel_of(4 * BEAT, |i| [if i < 4 * STEP { 0.0 } else { loud(i) }; 2]);
        let song = song_of(reel, |p| {
            let mut p = p.hold(0, 4)?.reach(0, Reach::Span)?.grains(0, c)?;
            for step in 4..16 {
                p = p.rest(step)?;
            }
            Ok(p)
        });
        render(&song, 4 * BEAT)
    };
    let most = |out: &[f32]| out.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    let (open, held) = (most(&play(cloud)), most(&play(cloud.struck())));
    println!("past the stretch: {open} not struck, {held} struck");
    assert!(open > 0.05, "a cloud not struck reads on: {open}");
    assert!(held < 0.5 * 0.00316, "a struck cloud does not: {held}");
}

/// A reel lies in pieces, and nobody hears where they join: a head there, between
/// frames, at its slowest and its fastest, and at both ends of the reel, reads to
/// the bit what it reads of the same sound in one run.
#[test]
fn a_reel_in_pieces_reads_as_one_run_of_sound() {
    let sinc = dsp::read::Sinc::new();
    for frames in [1, 100, PIECE, PIECE + 1, 2 * PIECE + 10, 3 * PIECE - 1] {
        let sound = |i: usize| [0.31f64, 0.47].map(|by| (i as f64 * by).sin() as f32);
        let whole = [0, 1].map(|c| (0..frames).map(|i| sound(i)[c]).collect::<Vec<f32>>());
        let r = reel_of(frames, sound);
        assert!(r.recorded() == frames as u64 && r.channels() == whole);
        let joins = [0, PIECE, 2 * PIECE, 3 * PIECE, frames];
        for at in joins
            .iter()
            .flat_map(|j| (-300..300).map(move |d| *j as f64 + f64::from(d)))
        {
            for (off, speed) in [(0.0, 1.0), (0.37, 1.0), (0.5, 2.9), (0.123_456_789, 8.0)] {
                let pos = at + off;
                let (ch, from) = r.around(pos).unwrap();
                let run = [&whole[0][..], &whole[1][..]];
                let read = |ch, pos| sinc.read_all(ch, pos, speed).map(f32::to_bits);
                assert_eq!(
                    read(ch, pos - from),
                    read(run, pos),
                    "{frames}: {pos} at {speed}"
                );
                let read = |ch: [&[f32]; 2], pos| ch.map(|c| dsp::read::cubic(c, pos).to_bits());
                assert_eq!(
                    read(ch, pos - from),
                    read(run, pos),
                    "{frames}: {pos}, cubic"
                );
            }
            let i = at as i64;
            let own = usize::try_from(i).ok().filter(|i| *i < frames);
            assert_eq!(r.at(i), own.map_or([0.0; 2], sound));
        }
        assert_eq!(r.missed(), 0);
    }
}

/// A song played while its tape is still being recorded, a little ahead of the head,
/// is to the bit the song with the tape finished first; and what comes onto the tape
/// is. (The fault: a recording that falls behind. It is told, [`Reel::missed`], and
/// heard.)
#[test]
fn a_song_plays_a_tape_still_being_recorded() {
    let source = song_of(reel(8 * BEAT), |p| p.edges(0, Edges::HARD));
    let span = Capture {
        from: Beat::whole(1),
        to: Beat::whole(9),
        tail: Beat::ZERO,
        tap: Tap::Master,
    };
    let finished = capture(&source, span).unwrap();
    assert!(finished.reel().frames() > 5 * PIECE as u64);
    let frames = 9 * BEAT;
    let want = render(&song_of(finished.reel().clone(), Ok), frames);

    let played = |ahead: usize| {
        let mut recording = Recording::new(&source, span).unwrap();
        let taken = recording.taken();
        // (Built before there is anything on it.)
        assert_eq!(taken.reel().recorded(), 0);
        let song = song_of(taken.reel().clone(), Ok);
        let config = crate::mixer::Config {
            rate: RATE,
            ..crate::mixer::Config::default()
        };
        let (mut host, engine) = crate::mixer::Host::new(&config).unwrap();
        host.seek_at(&song, EngineFrame(0), SongFrame(0)).unwrap();
        let mut r = crate::mixer::Render::new(engine);
        let mut out = vec![0.0; 2 * frames];
        for (k, block) in out.chunks_mut(2 * 1024).enumerate() {
            // (The song reads its tape from its second beat on.)
            let head = ((k + 1) * 1024).saturating_sub(BEAT);
            let to = (head + ahead).min(8 * BEAT) as u64;
            while ahead > 0 && taken.reel().recorded() < to && !recording.advance() {}
            r.pull(block, 2);
        }
        let missed = taken.reel().missed();
        let after = recording.finish().unwrap();
        assert!(Arc::ptr_eq(after.reel(), taken.reel()) && after.reel() == finished.reel());
        (out == want, missed)
    };
    assert_eq!(played(1024), (true, 0));
    let (same, missed) = played(0);
    assert!(!same && missed > 0, "{missed} missed");
}

/// Two reels nothing is on yet are not one: only what is recorded whole is compared.
#[test]
fn an_unrecorded_reel_is_only_itself() {
    let [a, b] = [0, 1].map(|_| Reel::blank(RATE, 100).unwrap());
    let itself = &a;
    assert!(*itself == a && a != b);
    assert!(Reel::blank(RATE, 0).is_err() && Reel::blank(0, 100).is_err());
}
