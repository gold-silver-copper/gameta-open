//! The engine's laws, on two stand-in nodes: `Tone` (sines with an envelope
//! and a per-note pitch curve) and `Thru` (an input times a level).

use crate::mixer::*;
use assert_no_alloc::{assert_no_alloc, violation_count};
use crate::song::*;
use std::sync::{Arc, Mutex};

/// Counts every allocation and free made inside `assert_no_alloc`.
#[global_allocator]
static COUNTED: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const RATE: u32 = 48_000;
/// Frames in one beat at 120 bpm.
const BEAT: u64 = 24_000;

#[derive(Debug, Clone, PartialEq)]
struct Tone {
    attack: u32,
    release: u32,
    /// A pool smaller than the compiler's, to force steals.
    cap: Option<usize>,
}
#[derive(Debug, Clone, Copy, PartialEq)]
struct Hit(f32);
kind!(Tone {
    hit: Hit,
    ports: {
        PITCH: Cents = Held(-2400.0, 2400.0, 0.0),
        LEVEL: Gain = Audio(0.0, 4.0, 1.0),
    },
    shape: |t| Shape { audio_out: 1, tail: t.release, ..Shape::default() },
    make: |t, p| Voices::new(t, p),
    playable: |h| h.0.is_finite() && h.0 > 0.0,
});

struct Voice {
    occ: Occurrence,
    hz: f64,
    vel: f32,
    phase: f64,
    n: u64,
    rel: Option<(u64, f32)>,
    /// The pitch it read at its `Off`, held while it releases.
    held: Option<f32>,
    born: u64,
}

struct Voices {
    rate: f64,
    attack: u64,
    release: u64,
    cap: usize,
    voices: Vec<Voice>,
    born: u64,
}

impl Voices {
    fn level(&self, v: &Voice) -> f32 {
        match v.rel {
            None => (v.n as f32 / self.attack as f32).min(1.0),
            Some((k, at)) => at * (1.0 - k as f32 / self.release as f32).max(0.0),
        }
    }

    fn apply(&mut self, cx: &mut Run<'_>, ev: &Event) {
        match ev.what {
            What::On {
                hit,
                velocity,
                elapsed,
                ..
            } => {
                let hz = f64::from(cx.hit::<Hit>(hit).unwrap().0);
                self.born += 1;
                let v = Voice {
                    occ: ev.occ,
                    hz,
                    vel: velocity,
                    phase: (elapsed as f64 * hz / self.rate).fract(),
                    n: elapsed,
                    rel: None,
                    held: None,
                    born: self.born,
                };
                if self.voices.len() < self.cap {
                    self.voices.push(v);
                } else if let Some(old) = self.voices.iter_mut().min_by_key(|v| v.born) {
                    *old = v;
                    cx.steal();
                }
            }
            What::Onset { .. } => {}
            What::Off => {
                if let Some(i) = self
                    .voices
                    .iter()
                    .position(|v| v.occ == ev.occ && v.rel.is_none())
                {
                    let lv = self.level(&self.voices[i]);
                    let pitch = cx.note_value(ev.occ, Tone::PITCH).at(ev.at as usize);
                    self.voices[i].rel = Some((0, lv));
                    self.voices[i].held = Some(pitch);
                }
            }
        }
    }

    fn render(&mut self, cx: &mut Run<'_>, from: usize, to: usize) {
        let level = cx.value(Tone::LEVEL);
        for i in 0..self.voices.len() {
            let pitch = cx.note_value(self.voices[i].occ, Tone::PITCH);
            for k in from..to {
                let x = (self.voices[i].phase * std::f64::consts::TAU).sin() as f32;
                cx.output(0)[k] +=
                    x * self.level(&self.voices[i]) * self.voices[i].vel * level.at(k);
                let v = &mut self.voices[i];
                let cents = v.held.unwrap_or_else(|| pitch.at(k));
                v.phase = (v.phase + v.hz * (f64::from(cents) / 1200.0).exp2() / self.rate).fract();
                v.n += 1;
                if let Some((r, _)) = &mut v.rel {
                    *r += 1;
                }
            }
        }
        let release = self.release;
        self.voices
            .retain(|v| v.rel.is_none_or(|(r, _)| r < release));
    }
}

impl Voices {
    fn new(t: &Tone, p: Prepare) -> Voices {
        let cap = t.cap.unwrap_or(p.pool).max(1);
        Voices {
            rate: f64::from(p.rate),
            attack: u64::from(t.attack.max(1)),
            release: u64::from(t.release.max(1)),
            cap,
            voices: Vec::with_capacity(cap),
            born: 0,
        }
    }
}

impl Node for Voices {
    fn reset(&mut self) {
        self.voices.clear();
        self.born = 0;
    }
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let mut from = 0;
        for ev in cx.events() {
            let at = ev.at as usize;
            if at > from {
                self.render(cx, from, at);
                from = at;
            }
            self.apply(cx, ev);
        }
        self.render(cx, from, cx.frames());
        if self.voices.is_empty() {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}

/// An input times a level read per sample.
#[derive(Debug, Clone, PartialEq)]
struct Thru;
kind!(Thru {
    hit: NoNotes,
    ports: { GAIN: Gain = Audio(0.0, 4.0, 1.0) },
    shape: |_| Shape { audio_in: 1, audio_out: 1, ..Shape::default() },
    make: |_, _| Times,
    playable: |_| true,
});
struct Times;
impl Node for Times {
    fn reset(&mut self) {}
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let gain = cx.value(Thru::GAIN);
        let input = cx.input(0);
        for (i, (o, x)) in cx.output(0).iter_mut().zip(input).enumerate() {
            *o = x * gain.at(i);
        }
        if input.iter().all(|&x| x == 0.0) {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}
fn b(n: i64, d: u32) -> Beat {
    Beat::ratio(n, d).unwrap()
}

/// 120 bpm, with the song's frame 0 at song frame `shift`.
fn map(shift: u64) -> TempoMap {
    TempoMap::anchored(
        RATE,
        (Beat::ZERO, SongFrame(shift)),
        &[(Beat::ZERO, Tempo::hold(120_000).unwrap())],
    )
    .unwrap()
}

fn tone() -> Tone {
    Tone {
        attack: 480,
        release: 2_400,
        cap: None,
    }
}

fn note(id: u32, at: Beat, len: Beat, hz: f32) -> Note<Tone> {
    Note::new(at, len, Hit(hz)).id(NoteId(id)).velocity(0.2)
}

fn chord(s: &mut SongBuilder, t: NodeRef<Tone>) {
    for (i, hz) in [220.0, 277.2, 329.6].into_iter().enumerate() {
        s.note(t, note(1 + i as u32, Beat::ZERO, Beat::whole(2), hz));
    }
}

/// The standard song: a chord, a bent note and a short late note on a tone,
/// through a level ramp to the master. `edit` adds to it.
fn band(shift: u64, edit: impl FnOnce(&mut SongBuilder, NodeRef<Tone>)) -> Song {
    let mut s = SongBuilder::new(map(shift));
    let fx = s.add_as(NodeId(1), Thru);
    let t = s.add_as(NodeId(2), tone());
    s.audio(t, 0, fx, 0);
    s.output(fx, 0, 0);
    s.bind(
        fx,
        Thru::GAIN,
        Curve::new([(Beat::ZERO, 0.5), (Beat::whole(3), 1.5)]),
    );
    chord(&mut s, t);
    let bend = Curve::new([
        (Beat::ZERO, 0.0),
        (b(1, 2), 200.0),
        (Beat::whole(1), -150.0),
    ]);
    s.note(t, note(4, b(1, 3), b(3, 2), 440.0).curve(Tone::PITCH, bend));
    s.note(t, note(5, b(7, 3), b(1, 7), 523.3));
    edit(&mut s, t);
    s.build().unwrap()
}

/// Step `quanta` times, each inside `assert_no_alloc`: any allocation or free fails.
fn run(e: &mut Engine, quanta: usize, out: &mut Vec<f32>) {
    for _ in 0..quanta {
        let before = violation_count();
        let block = assert_no_alloc(|| e.step().first().copied().unwrap_or([0.0; Q]));
        assert_eq!(violation_count(), before, "allocation or free inside step");
        out.extend_from_slice(&block);
    }
}

/// A host and engine with `song` landed at engine frame 0, song frame `to`.
fn start_at(song: &Song, to: u64) -> (Host, Engine) {
    let (mut host, engine) = Host::new(&Config::default()).unwrap();
    assert_eq!(host.seek_at(song, EngineFrame(0), SongFrame(to)), Ok(()));
    (host, engine)
}

fn start(song: &Song) -> (Host, Engine) {
    start_at(song, 0)
}

fn render_q(song: &Song, quanta: usize) -> Vec<f32> {
    let (_h, mut e) = start(song);
    let mut out = Vec::new();
    run(&mut e, quanta, &mut out);
    out
}

fn at(f: u64) -> EngineFrame {
    EngineFrame(f)
}

fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0, |m, v| m.max(v.abs()))
}

#[test]
fn twice_in_one_run_is_bit_equal_and_finite() {
    let song = band(0, |_, _| {});
    let (a, z) = (render_q(&song, 1_500), render_q(&song, 1_500));
    assert_eq!(a, z);
    assert!(a.iter().all(|x| x.is_finite()));
    // Not silence (the law is about bits, so it must have bits to compare).
    assert!(peak(&a) > 0.1, "peak {}", peak(&a));
}

#[test]
fn caller_buffers_of_any_size_are_bit_equal() {
    let song = band(0, |_, _| {});
    let whole = render(&song, 64_000, 1).unwrap();
    for size in [1usize, 64, 199, 256, 1000] {
        let (_h, e) = start(&song);
        let mut r = Render::new(e);
        let mut out = vec![0.0; 64_000];
        for chunk in out.chunks_mut(size) {
            r.pull(chunk, 1);
        }
        assert_eq!(out, whole, "caller buffer {size}");
    }
}

#[test]
fn a_constant_curve_equals_the_static_value() {
    let plain = band(0, |_, _| {});
    let flat_level = band(0, |s, t| {
        s.bind(
            t,
            Tone::LEVEL,
            Curve::new([(Beat::ZERO, 1.0), (b(1, 3), 1.0), (Beat::whole(2), 1.0)]),
        )
    });
    assert_eq!(render_q(&plain, 1_500), render_q(&flat_level, 1_500));
    let flat = band(0, |s, t| {
        let c = Curve::new([(Beat::ZERO, 0.0), (b(1, 5), 0.0), (b(1, 3), 0.0)]);
        s.note(t, note(9, b(13, 5), b(1, 2), 330.0).curve(Tone::PITCH, c));
    });
    let unbent = band(0, |s, t| s.note(t, note(9, b(13, 5), b(1, 2), 330.0)));
    assert_eq!(render_q(&flat, 1_500), render_q(&unbent, 1_500));
}

#[test]
fn a_no_op_swap_mid_quantum_is_bit_equal() {
    let song = band(0, |_, _| {});
    let straight = render_q(&song, 1_500);
    let (mut host, mut e) = start(&song);
    let mut out = Vec::new();
    run(&mut e, 100, &mut out);
    let before = e.sounding();
    let land = 100 * Q as u64 + 17;
    assert_eq!(host.continue_at(&song, at(land)), Ok(()));
    run(&mut e, 1, &mut out);
    assert_eq!(e.sounding(), before, "a kept note was struck again");
    run(&mut e, 1_399, &mut out);
    assert_eq!(out, straight);
    assert_eq!(host.read().map(|r| (r.plans, r.faults)), Some((2, 0)));
}

#[test]
fn shifting_a_song_by_k_frames_shifts_its_output_by_exactly_k() {
    let base = render_q(&band(0, |_, _| {}), 1_500);
    for k in [1usize, 17, 63] {
        let shifted = render_q(&band(k as u64, |_, _| {}), 1_500);
        assert!(shifted[..k].iter().all(|&x| x == 0.0));
        let d = shifted[k..].iter().zip(&base).position(|(a, b)| a != b);
        assert!(
            d.is_none(),
            "k = {k}: first difference at {d:?}: {:?} vs {:?}",
            d.map(|d| shifted[k + d]),
            d.map(|d| base[d])
        );
    }
}

#[test]
fn a_stale_off_and_value_after_a_steal_are_never_heard() {
    let mut s = SongBuilder::new(map(0));
    let t = s.add_as(
        NodeId(1),
        Tone {
            cap: Some(1),
            ..tone()
        },
    );
    s.output(t, 0, 0);
    s.note(t, note(1, Beat::ZERO, Beat::whole(2), 220.0));
    let song = s.build().unwrap();
    let play = |stale: bool, bend_successor: bool| {
        let (mut host, mut e) = start(&song);
        let mut out = Vec::new();
        run(&mut e, 10, &mut out);
        let a = e.sounding()[0].1;
        let succ = host.inject(t, Ev::on(Hit(330.0), 0.5)).unwrap();
        run(&mut e, 10, &mut out);
        if stale {
            assert!(host.inject(t, Ev::off(a)).is_ok());
            assert!(host.inject(t, Ev::set(a, Tone::PITCH, 700.0)).is_ok());
        }
        if bend_successor {
            assert!(host.inject(t, Ev::set(succ, Tone::PITCH, 700.0)).is_ok());
        }
        run(&mut e, 900, &mut out);
        // Once the written note has ended, an Off for it is stale and counted.
        assert!(host.inject(t, Ev::off(a)).is_ok());
        run(&mut e, 2, &mut out);
        (out, host.read().unwrap())
    };
    let (clean, r) = play(false, false);
    let (stale, _) = play(true, false);
    assert_eq!(clean, stale);
    assert_eq!((r.steals, r.stale), (1, 1));
    let (bent, _) = play(false, true);
    assert_ne!(clean, bent, "a value for the live occurrence must be heard");
}

#[test]
fn skipping_dormant_quanta_equals_rendering_them_including_the_wake() {
    let song = band(0, |s, t| s.note(t, note(8, Beat::whole(6), b(1, 4), 660.0)));
    let skipped = render_q(&song, 2_600);
    let (_h, mut e) = start(&song);
    e.skipping(false);
    let mut rendered = Vec::new();
    run(&mut e, 2_600, &mut rendered);
    assert_eq!(skipped, rendered);
    assert!(
        peak(&rendered[6 * BEAT as usize..]) > 0.05,
        "the wake must sound"
    );
}

/// One tone per id, each on the master, each holding one long note (with
/// spare voices, so a voice nobody released stays audible).
fn tones(ids: &[u32]) -> Song {
    let mut s = SongBuilder::new(map(0));
    for &id in ids {
        let t = s.add_as(
            NodeId(id),
            Tone {
                cap: Some(4),
                ..tone()
            },
        );
        s.output(t, 0, 0);
        s.note(t, note(id, Beat::ZERO, Beat::whole(8), 110.0 * id as f32));
    }
    s.build().unwrap()
}

fn credit_law(h: &Host) {
    let c = h.credit();
    assert_eq!(c.free + c.reserved + c.in_ring, c.capacity, "{c:?}");
}

#[test]
fn the_garbage_credit_law_holds_after_every_operation() {
    let (mut host, mut e) = Host::new(&Config {
        garbage: 4,
        ..Config::default()
    })
    .unwrap();
    let mut out = Vec::new();
    let songs = [
        tones(&[1, 2, 3, 4]),
        tones(&[1, 2]),
        tones(&[2, 3]),
        tones(&[1, 2, 3, 4]),
        tones(&[4]),
    ];
    let t: NodeRef<Tone> = SongBuilder::new(map(0)).add_as(NodeId(2), tone());
    let mut refused = 0;
    for (i, song) in songs.iter().enumerate() {
        if host.inject(t, Ev::on(Hit(500.0), 0.1)).is_ok() {
            credit_law(&host);
        }
        let land = (i as u64 * 20 + 1) * Q as u64;
        let send = |host: &mut Host| match i {
            0 => host.seek_at(song, at(land), SongFrame(0)),
            _ => host.continue_at(song, at(land)),
        };
        // A refused plan is not sent; let garbage come back and send it again.
        while let Err(r) = send(&mut host) {
            assert_eq!(r, Refusal::Backpressure);
            credit_law(&host);
            refused += 1;
            run(&mut e, 1, &mut out);
            credit_law(&host);
        }
        credit_law(&host);
        if i % 2 == 0 {
            // The next plan goes out before this one lands.
            continue;
        }
        for _ in 0..20 {
            run(&mut e, 1, &mut out);
            credit_law(&host);
        }
        if i % 4 == 1 {
            host.drain();
            credit_law(&host);
        }
    }
    run(&mut e, 40, &mut out);
    host.drain();
    let c = host.credit();
    assert_eq!((c.free, c.reserved, c.in_ring), (c.capacity, 0, 0));
    assert!(refused > 0, "the model never reached backpressure");
    assert_eq!(host.read().map(|r| r.faults), Some(0));
}

#[test]
fn a_swap_retiring_three_nodes_with_one_free_slot_is_refused_and_unheard() {
    let all = tones(&[1, 2, 3, 4]);
    let play = |try_far: bool| {
        let (mut host, mut e) = Host::new(&Config {
            garbage: 4,
            ..Config::default()
        })
        .unwrap();
        assert_eq!(host.seek_at(&all, at(0), SongFrame(0)), Ok(()));
        let mut out = Vec::new();
        run(&mut e, 10, &mut out);
        // Three no-op plans in flight hold three of the four slots.
        for k in 0..3u64 {
            assert_eq!(host.continue_at(&all, at((20 + k) * Q as u64)), Ok(()));
        }
        assert_eq!(host.credit().free, 1);
        if try_far {
            let far = host.continue_at(&tones(&[1]), at(23 * Q as u64));
            assert_eq!(far, Err(Refusal::Backpressure));
            assert_eq!(host.credit().free, 1);
        }
        run(&mut e, 500, &mut out);
        (out, host)
    };
    let (never, _) = play(false);
    let (tried, mut host) = play(true);
    assert_eq!(never, tried);
    // Once the plans in flight have landed and their garbage is drained, it goes through.
    assert_eq!(host.continue_at(&tones(&[1]), at(600 * Q as u64)), Ok(()));
}

#[test]
fn the_residual_of_a_swap_after_its_known_fade_is_under_minus_60_dbfs() {
    let (both, one) = (tones(&[1, 2]), tones(&[1]));
    let (a, c) = (render_q(&both, 600), render_q(&one, 600));
    let land = 300 * Q as u64 + 5;
    let (mut host, mut e) = start(&both);
    assert_eq!(host.continue_at(&one, at(land)), Ok(()));
    let mut out = Vec::new();
    run(&mut e, 600, &mut out);
    let mut worst = 0.0f32;
    for (i, ((y, a), c)) in out.iter().zip(&a).zip(&c).enumerate() {
        let after = (i as u64).saturating_sub(land) as f32;
        let fade = if (i as u64) < land {
            1.0
        } else {
            (1.0 - after / FADE as f32).max(0.0)
        };
        worst = worst.max((y - (c + fade * (a - c))).abs());
    }
    assert!(20.0 * worst.max(1e-12).log10() <= -60.0, "residual {worst}");
    assert!(peak(&a[land as usize..]) > 0.1);
}

#[test]
fn a_seek_during_a_fade_equals_a_fresh_engine_at_that_frame() {
    let (all, one) = (tones(&[1, 2, 3, 4]), tones(&[1]));
    let (mut host, mut e) = start(&all);
    let mut out = Vec::new();
    run(&mut e, 100, &mut out);
    let land = 100 * Q as u64;
    assert_eq!(host.continue_at(&one, at(land)), Ok(()));
    run(&mut e, 2, &mut out);
    assert_eq!(e.fading(), 3);
    let (seek_at, song_at) = (102 * Q as u64, 5_000u64);
    assert_eq!(host.seek_at(&one, at(seek_at), SongFrame(song_at)), Ok(()));
    let mut sought = Vec::new();
    run(&mut e, 400, &mut sought);
    assert_eq!(e.fading(), 0);
    let (_h, mut fresh) = start_at(&one, song_at);
    let mut want = Vec::new();
    run(&mut fresh, 400, &mut want);
    assert_eq!(sought, want);
}

/// One note on every beat of bars `lo..hi` (4 beats a bar), named by its beat.
fn bars(lo: i64, hi: i64) -> Song {
    let mut s = SongBuilder::new(map(0));
    let t = s.add_as(NodeId(1), tone());
    s.output(t, 0, 0);
    for beat in lo * 4..hi * 4 {
        let hz = 220.0 + 20.0 * (beat % 7) as f32;
        s.note(t, note(beat as u32, Beat::whole(beat), b(3, 2), hz));
    }
    s.build().unwrap()
}

#[test]
fn overlapping_streamed_plans_equal_the_whole_song_even_when_late() {
    let quanta = (12 * 4 * BEAT) as usize / Q;
    let whole = render_q(&bars(0, 12), quanta);
    for late in [0u64, 3_054] {
        let (mut host, mut e) = start(&bars(0, 7));
        let land = 5 * 4 * BEAT;
        let mut out = Vec::new();
        run(&mut e, ((land + late) / Q as u64) as usize, &mut out);
        assert_eq!(host.continue_at(&bars(3, 12), at(land)), Ok(()));
        run(&mut e, quanta - out.len() / Q, &mut out);
        assert_eq!(out, whole, "landing {late} frames late");
        assert_eq!(host.read().map(|r| r.faults), Some(0));
    }
}

/// A loop from beat 1 over a note that covers its start and one that crosses its end.
fn looped(turn: Turn, len: Beat) -> Song {
    let mut s = SongBuilder::new(map(0));
    let t = s.add_as(NodeId(1), tone());
    s.output(t, 0, 0);
    s.note(t, note(1, b(1, 2), Beat::whole(3), 220.0));
    s.note(t, note(2, b(3, 2), Beat::whole(1), 330.0));
    s.looped(
        Beat::whole(1),
        Beat::whole(1).checked_add(len).unwrap(),
        turn,
    );
    s.build().unwrap()
}

#[test]
fn a_loop_turn_follows_its_policy_and_a_loop_shorter_than_a_quantum_turns_inside_one() {
    let to_turn = (2 * BEAT) as usize / Q;
    let mut seen = Vec::new();
    let mut outs = Vec::new();
    for turn in [Turn::Restrike, Turn::Hold] {
        let (_h, mut e) = start(&looped(turn, Beat::whole(1)));
        let mut out = Vec::new();
        run(&mut e, to_turn, &mut out);
        let before = e.sounding();
        run(&mut e, 1, &mut out);
        seen.push((before, e.sounding()));
        run(&mut e, 2_000, &mut out);
        outs.push(out);
    }
    let ((rb, ra), (hb, ha)) = (&seen[0], &seen[1]);
    assert_eq!(rb.len(), 2);
    // Restrike: the covering note continues; the crossing one is released at the turn.
    assert_eq!(
        *ra,
        rb.iter()
            .filter(|n| n.0 == NoteId(1))
            .copied()
            .collect::<Vec<_>>()
    );
    // Hold: both continue as the same occurrences.
    assert_eq!(ha, hb);
    assert_ne!(outs[0], outs[1]);
    // 40 frames: the loop turns at least once inside every quantum.
    let short = looped(Turn::Restrike, b(1, 600));
    let (h, mut e) = start(&short);
    let mut out = Vec::new();
    run(&mut e, 2_000, &mut out);
    let r = h.read().unwrap();
    assert!(
        r.faults == 0 && r.song_frame >= BEAT && r.song_frame < BEAT + 40,
        "{r:?}"
    );
    assert_eq!(out, render_q(&short, 2_000));
    assert!(peak(&out) > 0.05);
}

#[test]
fn a_continued_note_keeps_its_occurrence_and_reads_the_new_plans_curve() {
    let bent = || {
        note(9, Beat::whole(1), Beat::whole(3), 300.0).curve(
            Tone::PITCH,
            Curve::new([(Beat::ZERO, 0.0), (Beat::whole(2), 1_200.0)]),
        )
    };
    let a = band(0, |s, t| s.note(t, bent()));
    // The same note behind two earlier ones, so its place in the lane moves (the pool does not grow).
    let moved = band(0, |s, t| {
        s.note(t, bent());
        for (k, at) in [Beat::ZERO, b(3, 4)].into_iter().enumerate() {
            s.note(
                t,
                note(20 + k as u32, at, b(1, 32), 900.0)
                    .curve(Tone::PITCH, Curve::constant(-2_400.0)),
            );
        }
    });
    let land = 3 * BEAT / 2;
    let (mut host, mut e) = start(&a);
    let mut out = Vec::new();
    run(&mut e, land as usize / Q, &mut out);
    let before = e.sounding();
    assert_eq!(host.continue_at(&moved, at(land)), Ok(()));
    run(&mut e, 1, &mut out);
    assert_eq!(e.sounding(), before);
    run(&mut e, 1_200, &mut out);
    let straight = render_q(&moved, out.len() / Q);
    assert_eq!(out[land as usize..], straight[land as usize..]);
    // A note a builder numbered is one note only with its own birth: the
    // same unnamed note in a song built apart, in the same order, is struck
    // afresh at a swap; the song edited (a note added) keeps it sounding.
    let unnamed = || {
        let mut s = SongBuilder::new(map(0));
        let t = s.add_as(NodeId(1), tone());
        s.output(t, 0, 0);
        s.note(t, Note::new(Beat::ZERO, Beat::whole(4), Hit(300.0)));
        (s.build().unwrap(), t)
    };
    let (first, t) = unnamed();
    let mut edited = first.edit();
    edited.note(t, Note::new(Beat::whole(6), Beat::whole(1), Hit(450.0)));
    let edited = edited.build().unwrap();
    // Two edits forked from one song, each adding the same held note
    // unnamed: two notes, born apart, struck afresh at a swap between them.
    let fork = || {
        let mut e = first.edit();
        e.note(t, Note::new(Beat::ZERO, Beat::whole(4), Hit(600.0)));
        e.build().unwrap()
    };
    let (left, right) = (fork(), fork());
    for (from, next, kept) in [
        (&first, unnamed().0, false),
        (&first, edited, true),
        (&left, right, false),
    ] {
        let (mut host, mut e) = start(from);
        let mut out = Vec::new();
        run(&mut e, land as usize / Q, &mut out);
        let before = e.sounding();
        assert_eq!(host.continue_at(&next, at(land)), Ok(()));
        run(&mut e, 1, &mut out);
        assert_eq!(e.sounding() == before, kept, "kept: {kept}");
    }
    // And a node the builder numbered is its song's: two songs built apart,
    // each an echo of a tone, are two echoes (the old one's tail is not
    // heard in a silent new song); named the same, they are one.
    let echo = |sounds: bool, named: bool| {
        let mut s = SongBuilder::new(map(0));
        let t = s.add(tone());
        let d = if named {
            s.add_as(
                NodeId(9),
                Delay {
                    frames: BEAT as u32,
                },
            )
        } else {
            s.add(Delay {
                frames: BEAT as u32,
            })
        };
        s.audio(t, 0, d, 0);
        s.output(d, 0, 0);
        if sounds {
            s.note(t, note(1, Beat::ZERO, b(1, 4), 440.0));
        }
        s.build().unwrap()
    };
    for named in [false, true] {
        let (mut host, mut e) = start(&echo(true, named));
        let mut out = Vec::new();
        let land = BEAT / 2;
        run(&mut e, land as usize / Q, &mut out);
        assert_eq!(host.continue_at(&echo(false, named), at(land)), Ok(()));
        run(&mut e, 2 * BEAT as usize / Q, &mut out);
        let tail = peak(&out[land as usize + Q..]);
        assert_eq!(
            tail > 0.01,
            named,
            "named {named}: the old echo's tail {tail}"
        );
    }
}

#[test]
fn an_injected_note_lands_on_the_next_quantum_like_a_written_one() {
    let quanta = 37;
    let song = |written: bool| {
        let mut s = SongBuilder::new(map(0));
        let t = s.add_as(NodeId(1), tone());
        s.output(t, 0, 0);
        if written {
            let at = b(quanta * Q as i64, BEAT as u32);
            s.note(
                t,
                Note::new(at, Beat::whole(1), Hit(440.0))
                    .id(NoteId(1))
                    .velocity(0.5),
            );
        }
        (s.build().unwrap(), t)
    };
    let (empty, t) = song(false);
    let (mut host, mut e) = start(&empty);
    let mut out = Vec::new();
    run(&mut e, quanta as usize, &mut out);
    assert!(host.inject(t, Ev::on(Hit(440.0), 0.5)).is_ok());
    run(&mut e, 200, &mut out);
    assert_eq!(out, render_q(&song(true).0, quanta as usize + 200));
    assert!(peak(&out) > 0.1);
}

#[test]
fn edges_run_in_dependency_order_whatever_the_ids() {
    let mut s = SongBuilder::new(map(0));
    let half = s.add_as(NodeId(1), Thru);
    let t = s.add_as(NodeId(2), tone());
    s.audio(t, 0, half, 0);
    s.output(half, 0, 1);
    // Its gain from live word 0, mapped onto 0..=1.
    s.bind(half, Thru::GAIN, Source::live(0, Map::onto(0.0, 1.0)));
    chord(&mut s, t);
    let (host, mut e) = start(&s.build().unwrap());
    host.live(0).unwrap().set(0.5);
    let mut routed = Vec::new();
    for _ in 0..800 {
        routed.extend_from_slice(&e.step()[1]);
    }
    let mut s = SongBuilder::new(map(0));
    let t = s.add_as(NodeId(2), tone());
    s.output(t, 0, 0);
    chord(&mut s, t);
    let want: Vec<f32> = render_q(&s.build().unwrap(), 800)
        .iter()
        .map(|x| x * 0.5)
        .collect();
    assert_eq!(routed, want);
    assert!(peak(&want) > 0.05);
}

#[test]
fn a_reader_never_sees_a_torn_page_and_the_engine_never_allocates() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let song = band(0, |_, _| {});
    let (mut host, mut e) = start(&song);
    let reader = host.reader();
    let done = std::sync::Arc::new(AtomicBool::new(false));
    let stop = done.clone();
    let audio = std::thread::spawn(move || {
        let mut violations = 0;
        for _ in 0..20_000 {
            let before = violation_count();
            assert_no_alloc(|| {
                e.step();
            });
            violations += violation_count() - before;
        }
        stop.store(true, Ordering::Release);
        violations
    });
    let (mut pages, mut last) = (0u64, 0u64);
    while !done.load(Ordering::Acquire) {
        if let Some(r) = reader.read() {
            assert!(r.coherent(), "torn page {r:?}");
            assert!(r.quanta >= last);
            (pages, last) = (pages + 1, r.quanta);
        }
        host.live(0).unwrap().set(pages as f32);
        let land = (last + 4) * Q as u64;
        let _ = host.continue_at(&song, at(land));
    }
    assert_eq!(audio.join().unwrap(), 0);
    assert!(pages > 0);
    assert_eq!(host.read().map(|r| (r.quanta, r.faults)), Some((20_000, 0)));
}

// Round 1 review leads: each test failed at 5658746e5 (as written against its API).

#[derive(Debug, Clone, Copy, PartialEq)]
enum Seen {
    On(Occurrence, u64, f32),
    Off(Occurrence, u64, f32),
    /// An onset (source occurrence, engine frame).
    Onset(Occurrence, u64),
    Foreign,
}

/// Records every event (with the engine frame and the per-note PITCH value it read there);
/// sounds 0.1 per held voice.
#[derive(Clone)]
struct Trace {
    log: Arc<Mutex<Vec<Seen>>>,
}
impl std::fmt::Debug for Trace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Trace")
    }
}
impl PartialEq for Trace {
    fn eq(&self, o: &Trace) -> bool {
        Arc::ptr_eq(&self.log, &o.log)
    }
}
kind!(Trace {
    hit: Hit,
    ports: { TPITCH: Cents = Held(-2400.0, 2400.0, 0.0) },
    shape: |_| Shape { audio_out: 1, ..Shape::default() },
    make: |t, _| Tracer { log: t.log.clone(), held: Vec::with_capacity(256) },
    playable: |_| true,
});
struct Tracer {
    log: Arc<Mutex<Vec<Seen>>>,
    held: Vec<Occurrence>,
}
impl Node for Tracer {
    fn reset(&mut self) {
        self.held.clear();
    }
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let mut from = 0;
        for ev in cx.events() {
            let at = ev.at as usize;
            let n = self.held.len() as f32 * 0.1;
            for o in cx.output(0)[from..at].iter_mut() {
                *o += n;
            }
            from = at;
            let v = cx.note_value(ev.occ, Trace::TPITCH).at(at);
            let frame = cx.now().0 + at as u64;
            let mut log = self.log.lock().unwrap();
            match ev.what {
                What::On { hit, .. } => {
                    if cx.hit::<Hit>(hit).is_none() {
                        log.push(Seen::Foreign);
                    }
                    log.push(Seen::On(ev.occ, frame, v));
                    if self.held.len() < self.held.capacity() {
                        self.held.push(ev.occ);
                    }
                }
                What::Off => {
                    log.push(Seen::Off(ev.occ, frame, v));
                    self.held.retain(|o| *o != ev.occ);
                }
                What::Onset { .. } => log.push(Seen::Onset(ev.occ, frame)),
            }
        }
        let n = self.held.len() as f32 * 0.1;
        let frames = cx.frames();
        for o in cx.output(0)[from..frames].iter_mut() {
            *o += n;
        }
        if self.held.is_empty() {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}
fn trace() -> (Trace, Arc<Mutex<Vec<Seen>>>) {
    let log = Arc::new(Mutex::new(Vec::with_capacity(100_000)));
    (Trace { log: log.clone() }, log)
}

/// Occurrences that got an On and no Off, in log order.
fn stuck(log: &[Seen]) -> Vec<Occurrence> {
    let mut held: Vec<Occurrence> = Vec::new();
    for s in log {
        match *s {
            Seen::On(o, ..) => held.push(o),
            Seen::Off(o, ..) => held.retain(|h| *h != o),
            Seen::Foreign | Seen::Onset(..) => {}
        }
    }
    held
}

fn trace_song(
    t: &Trace,
    notes: &[(u32, Beat, Beat)],
    edit: impl FnOnce(&mut SongBuilder, NodeRef<Trace>),
) -> Song {
    let mut s = SongBuilder::new(map(0));
    let n = s.add_as(NodeId(1), t.clone());
    s.output(n, 0, 0);
    for &(id, at, len) in notes {
        s.note(n, Note::new(at, len, Hit(220.0)).id(NoteId(id)));
    }
    edit(&mut s, n);
    s.build().unwrap()
}

#[test]
fn a1_a_dense_to_sparse_swap_releases_every_note() {
    let mut s = SongBuilder::new(map(0));
    let t = s.add_as(NodeId(1), tone());
    s.output(t, 0, 0);
    for i in 0..40 {
        s.note(
            t,
            Note::new(Beat::ZERO, Beat::whole(8), Hit(110.0 + i as f32))
                .id(NoteId(i))
                .velocity(0.2),
        );
    }
    let a = s.build().unwrap();
    let mut s = SongBuilder::new(map(0));
    let t = s.add_as(NodeId(1), tone());
    s.output(t, 0, 0);
    let b2 = s.build().unwrap();
    // No injected budget: only the rows carried over can hold the 40 notes.
    let (mut host, mut e) = Host::new(&Config {
        injected: 0,
        ..Config::default()
    })
    .unwrap();
    assert_eq!(host.seek_at(&a, at(0), SongFrame(0)), Ok(()));
    let mut out = Vec::new();
    run(&mut e, 2, &mut out);
    assert_eq!(host.continue_at(&b2, at(2 * Q as u64)), Ok(()));
    run(&mut e, 80, &mut out);
    let r = host.read().unwrap();
    assert!(
        peak(&out[out.len() - Q..]) < 0.05,
        "notes still sound: {}",
        peak(&out[out.len() - Q..])
    );
    assert_eq!(r.faults & fault::TABLE_FULL, 0, "{r:?}");
}

#[test]
fn a2_two_plans_on_one_frame_leave_no_orphan_on() {
    let (t, log) = trace();
    let base = trace_song(&t, &[], |_, _| {});
    let with_x = trace_song(&t, &[(7, Beat::ZERO, Beat::whole(4))], |_, _| {});
    for overdue in [false, true] {
        log.lock().unwrap().clear();
        let (mut host, mut e) = start(&base);
        let mut out = Vec::new();
        let land = 10 * Q as u64;
        let (a_at, b_at) = if overdue {
            // Past both stamps before either is sent: both land late, in one quantum.
            run(&mut e, 12, &mut out);
            assert!(e.now().0 > land);
            (land - 3, land - 1)
        } else {
            run(&mut e, 4, &mut out);
            (land, land)
        };
        assert_eq!(host.continue_at(&with_x, at(a_at)), Ok(()));
        assert_eq!(host.continue_at(&base, at(b_at)), Ok(()));
        run(&mut e, 30, &mut out);
        // The intermediate note is never struck, nor struck and released.
        let log = log.lock().unwrap();
        assert!(log.is_empty(), "overdue {overdue}: {:?}", *log);
    }
}

#[test]
fn a3_a_note_as_long_as_the_loop_ends_every_pass() {
    let (t, log) = trace();
    let song = trace_song(&t, &[(1, Beat::ZERO, b(1, 600))], |s, _| {
        s.looped(Beat::ZERO, b(1, 600), Turn::Restrike)
    });
    let (_h, mut e) = start(&song);
    let mut out = Vec::new();
    run(&mut e, 10, &mut out);
    let log = log.lock().unwrap();
    let ons = log.iter().filter(|s| matches!(s, Seen::On(..))).count();
    assert!(
        ons >= 15,
        "a 40-frame note in a 40-frame loop struck {ons} times in 640 frames"
    );
}

#[test]
fn a3_a_note_longer_than_the_loop_from_its_start_follows_the_policy() {
    for turn in [Turn::Restrike, Turn::Hold] {
        let (t, log) = trace();
        let song = trace_song(&t, &[(1, Beat::ZERO, b(1, 400))], |s, _| {
            s.looped(Beat::ZERO, b(1, 600), turn)
        });
        let (_h, mut e) = start(&song);
        let mut out = Vec::new();
        run(&mut e, 3, &mut out); // turns at 40, 80, 120, 160 inside 192 frames
        let log = log.lock().unwrap();
        let ons = log.iter().filter(|s| matches!(s, Seen::On(..))).count();
        assert!(
            ons >= 4,
            "{turn:?}: a 60-frame note in a 40-frame loop struck {ons} times in 192 frames"
        );
        // Each occurrence ends where the policy says: at the next turn under
        // Restrike, at its written length (60 frames) under Hold.
        let length = if turn == Turn::Hold { 60 } else { 40 };
        let mut ended = 0;
        for s in log.iter() {
            if let Seen::Off(occ, off, _) = *s {
                let on = log.iter().find_map(|s| match *s {
                    Seen::On(o, f, _) if o == occ => Some(f),
                    _ => None,
                });
                assert_eq!(on.map(|on| off - on), Some(length), "{turn:?}: {occ:?}");
                ended += 1;
            }
        }
        assert!(ended >= 2, "{turn:?}: only {ended} occurrences ended");
    }
}

#[test]
fn a3_an_equal_plan_landing_on_the_turn_keeps_hold() {
    let (t, _log) = trace();
    let song = trace_song(&t, &[(1, b(1, 1200), b(1, 600))], |s, _| {
        s.looped(Beat::ZERO, b(1, 600), Turn::Hold)
    });
    let straight = render_q(&song, 20);
    let (mut host, mut e) = start(&song);
    let mut out = Vec::new();
    assert_eq!(host.continue_at(&song, at(40)), Ok(()));
    run(&mut e, 20, &mut out);
    assert_eq!(out, straight);
}

#[test]
fn a4_an_injected_tap_queued_before_a_step_leaves_nothing_sounding() {
    let (t, log) = trace();
    let song = trace_song(&t, &[], |_, _| {});
    let tr: NodeRef<Trace> = SongBuilder::new(map(0)).add_as(NodeId(1), t.clone());
    let (mut host, mut e) = start(&song);
    let mut out = Vec::new();
    run(&mut e, 2, &mut out);
    let occ = host.inject(tr, Ev::on(Hit(300.0), 0.5)).unwrap();
    assert!(host.inject(tr, Ev::off(occ)).is_ok());
    run(&mut e, 10, &mut out);
    assert!(
        stuck(&log.lock().unwrap()).is_empty(),
        "{:?}",
        log.lock().unwrap()
    );
}

#[test]
fn a5_held_injected_notes_cannot_starve_a_written_chord() {
    let (t, log) = trace();
    let notes: Vec<(u32, Beat, Beat)> = (0..3)
        .map(|i| (i, Beat::whole(1), Beat::whole(1)))
        .collect();
    let song = trace_song(&t, &notes, |_, _| {});
    let tr: NodeRef<Trace> = SongBuilder::new(map(0)).add_as(NodeId(1), t.clone());
    let (mut host, mut e) = start(&song);
    let mut out = Vec::new();
    for _ in 0..40 {
        let _ = host.inject(tr, Ev::on(Hit(300.0), 0.1));
        run(&mut e, 1, &mut out);
    }
    run(&mut e, 400, &mut out);
    let written = log
        .lock()
        .unwrap()
        .iter()
        .filter(|s| matches!(s, Seen::On(o, ..) if o.0 < 1 << 63))
        .count();
    assert_eq!(
        written, 3,
        "the written chord lost notes to held injected ones"
    );
    let r = host.read().unwrap();
    assert_eq!(
        r.refused, 8,
        "32 injected notes may sound; the other 8 are refused, visibly"
    );
    assert_ne!(r.faults & fault::INJECT_FULL, 0);
}

#[test]
fn a5_an_off_through_another_nodes_handle_does_not_reach_this_node() {
    let (t, log) = trace();
    let mut s = SongBuilder::new(map(0));
    let a = s.add_as(NodeId(1), t.clone());
    let other = s.add_as(NodeId(2), tone());
    s.output(a, 0, 0);
    s.output(other, 0, 0);
    s.note(
        a,
        Note::new(Beat::ZERO, Beat::whole(4), Hit(220.0)).id(NoteId(1)),
    );
    let song = s.build().unwrap();
    let (mut host, mut e) = start(&song);
    let mut out = Vec::new();
    run(&mut e, 2, &mut out);
    let occ = e.sounding()[0].1;
    assert!(host.inject(other, Ev::off(occ)).is_ok());
    run(&mut e, 2, &mut out);
    let offs = log
        .lock()
        .unwrap()
        .iter()
        .filter(|s| matches!(s, Seen::Off(..)))
        .count();
    assert_eq!(offs, 0, "node 2's handle released node 1's note");
}

#[test]
fn a5_a_stale_typed_handle_after_its_id_is_reused_delivers_nothing_foreign() {
    let (t, log) = trace();
    let tone_ref = {
        let mut s = SongBuilder::new(map(0));
        s.add_as(NodeId(1), tone())
    };
    let song = trace_song(&t, &[], |_, _| {});
    let (mut host, mut e) = start(&song);
    let mut out = Vec::new();
    run(&mut e, 1, &mut out);
    let _ = host.inject(tone_ref, Ev::on(Hit(300.0), 0.1));
    run(&mut e, 2, &mut out);
    // Same hit type here, so check the kind instead: the trace node must not receive a Tone note.
    let ons = log
        .lock()
        .unwrap()
        .iter()
        .filter(|s| matches!(s, Seen::On(..)))
        .count();
    assert_eq!(ons, 0, "a Tone handle struck a Trace node");
}

#[test]
fn a6_a_cut_note_keeps_its_own_curve() {
    let (t, log) = trace();
    let bend_x = Curve::new([(Beat::ZERO, 0.0), (Beat::whole(4), 1_200.0)]);
    let x = trace_song(&t, &[], |s, n| {
        s.note(
            n,
            Note::new(Beat::ZERO, Beat::whole(4), Hit(220.0))
                .id(NoteId(1))
                .curve(Trace::TPITCH, bend_x),
        )
    });
    let y = trace_song(&t, &[], |s, n| {
        s.note(
            n,
            Note::new(Beat::ZERO, Beat::whole(4), Hit(220.0))
                .id(NoteId(2))
                .curve(Trace::TPITCH, Curve::constant(-2_000.0))
                .restrike(),
        )
    });
    let (mut host, mut e) = start(&x);
    let mut out = Vec::new();
    run(&mut e, 375, &mut out); // 24,000 frames: beat 1
    let land = 375 * Q as u64;
    assert_eq!(host.continue_at(&y, at(land)), Ok(()));
    run(&mut e, 2, &mut out);
    let log = log.lock().unwrap();
    let off = log.iter().find_map(|s| match s {
        Seen::Off(o, f, v) if o.0 == 1 => Some((*f, *v)),
        _ => None,
    });
    assert_eq!(off.map(|o| o.0), Some(land));
    let v = off.unwrap().1;
    assert!(
        (v - 300.0).abs() < 1.0,
        "the cut note read {v} cents at its Off; its own curve is at 300"
    );
}

#[test]
fn a7_a_late_start_reads_its_curve_at_its_elapsed_time() {
    let (t, log) = trace();
    let bend = Curve::new([(Beat::ZERO, 0.0), (b(1, 375), 1_200.0)]); // 64 frames to +1200
    let song = trace_song(&t, &[], |s, n| {
        s.note(
            n,
            Note::new(Beat::ZERO, Beat::whole(1), Hit(220.0))
                .id(NoteId(1))
                .curve(Trace::TPITCH, bend),
        )
    });
    let (_h, mut e) = start_at(&song, 32);
    let mut out = Vec::new();
    run(&mut e, 1, &mut out);
    let v = log
        .lock()
        .unwrap()
        .iter()
        .find_map(|s| match s {
            Seen::On(_, _, v) => Some(*v),
            _ => None,
        })
        .unwrap();
    assert!(
        (v - 600.0).abs() < 1.0,
        "a start 32 frames late read {v}, not the curve at 32 frames (600)"
    );

    // A note's own curve reaches through the frame of its `Off`, and on
    // every frame after it (in the same quantum too) the note reads what is
    // bound to the port: a note at 300 cents ending off the quantum's grid,
    // the port bound at -500 for every note.
    let len = 1_000u64;
    let mut s = SongBuilder::new(map(0));
    let r = s.add_as(NodeId(1), Reader);
    s.output(r, 0, 0);
    s.bind(r, Reader::RPITCH, Curve::constant(-500.0));
    let at = |f: u64| Beat::ratio(f as i64, 24_000).unwrap();
    let note = Note::new(Beat::ZERO, at(len), Hit(220.0)).id(NoteId(1));
    s.note(r, note.curve(Reader::RPITCH, Curve::constant(300.0)));
    let out = render(&s.build().unwrap(), 2_048, 1).unwrap();
    let off = len as usize;
    assert!(!off.is_multiple_of(Q), "the Off is off the grid");
    assert_eq!(out.get(off - 1), Some(&300.0), "its own before its Off");
    assert_eq!(out.get(off), Some(&300.0), "its own on its Off's frame");
    assert_eq!(
        out.get(off + 1),
        Some(&-500.0),
        "what is bound after it, in its quantum"
    );
}

/// Writes, on every frame, the `RPITCH` its last struck note reads (its own
/// curve, or what is bound to the port), held from that note's `On`.
#[derive(Debug, Clone, PartialEq)]
struct Reader;
kind!(Reader {
    hit: Hit,
    ports: { RPITCH: Cents = Held(-2400.0, 2400.0, 0.0) },
    shape: |_| Shape { audio_out: 1, ..Shape::default() },
    make: |_, _| Reading { occ: None },
    playable: |_| true,
});
struct Reading {
    occ: Option<Occurrence>,
}
impl Node for Reading {
    fn reset(&mut self) {
        self.occ = None;
    }
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        if let Some(ev) = cx
            .events()
            .iter()
            .find(|e| matches!(e.what, What::On { .. }))
        {
            self.occ = Some(ev.occ);
        }
        let frames = cx.frames();
        let Some(occ) = self.occ else {
            return Activity::Advance;
        };
        let v = cx.note_value(occ, Reader::RPITCH);
        for (i, o) in cx.output(0).iter_mut().take(frames).enumerate() {
            *o = v.at(i);
        }
        Activity::Advance
    }
}

/// Outputs a constant 1.0 on its one output.
#[derive(Debug, Clone, PartialEq)]
struct Dc;
kind!(Dc {
    hit: NoNotes,
    ports: {},
    shape: |_| Shape {
        audio_out: 1,
        ..Shape::default()
    },
    make: |_, _| DcNode,
    playable: |_| true,
});
struct DcNode;
impl Node for DcNode {
    fn reset(&mut self) {}
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        cx.output(0).fill(1.0);
        Activity::Advance
    }
}
#[test]
fn a8_a_removed_node_fades_with_silent_input() {
    let mut s = SongBuilder::new(map(0));
    let dc = s.add_as(NodeId(1), Dc);
    let fx = s.add_as(NodeId(2), Thru);
    s.audio(dc, 0, fx, 0);
    s.output(fx, 0, 0);
    let a = s.build().unwrap();
    let mut s = SongBuilder::new(map(0));
    let _dc = s.add_as(NodeId(1), Dc);
    let b2 = s.build().unwrap();
    let (mut host, mut e) = start(&a);
    let mut out = Vec::new();
    run(&mut e, 4, &mut out);
    assert_eq!(host.continue_at(&b2, at(4 * Q as u64)), Ok(()));
    run(&mut e, 2, &mut out);
    assert!(
        peak(&out[4 * Q..]) == 0.0,
        "the fading Thru replayed its old input: {}",
        peak(&out[4 * Q..])
    );
}

#[test]
fn a8_a_plan_with_fewer_channels_keeps_what_was_rendered() {
    let mut s = SongBuilder::new(map(0));
    let dc = s.add_as(NodeId(1), Dc);
    s.output(dc, 0, 1);
    let two = s.build().unwrap();
    let mut s = SongBuilder::new(map(0));
    let dc = s.add_as(NodeId(1), Dc);
    s.output(dc, 0, 0);
    let one = s.build().unwrap();
    let (mut host, e) = start(&two);
    let mut r = Render::new(e);
    let mut buf = vec![0.0; 2 * 2 * Q];
    r.pull(&mut buf[..2 * Q], 2);
    assert_eq!(host.continue_at(&one, at(Q as u64 + 17)), Ok(()));
    r.pull(&mut buf[2 * Q..], 2);
    let ch1: Vec<f32> = buf[2 * Q..].chunks(2).take(17).map(|f| f[1]).collect();
    assert!(
        ch1.iter().all(|&x| x == 1.0),
        "channel 1 before the landing was erased: {ch1:?}"
    );
}

#[test]
fn a9_one_step_consumes_a_bounded_number_of_commands() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let (t, _log) = trace();
    let song = trace_song(&t, &[], |_, _| {});
    let tr: NodeRef<Trace> = SongBuilder::new(map(0)).add_as(NodeId(1), t.clone());
    let (mut host, mut e) = Host::new(&Config {
        inject: 2,
        ..Config::default()
    })
    .unwrap();
    assert_eq!(host.seek_at(&song, at(0), SongFrame(0)), Ok(()));
    let stop = Arc::new(AtomicBool::new(false));
    let s2 = stop.clone();
    let reader = host.reader();
    let audio = std::thread::spawn(move || {
        let mut worst = 0;
        let mut last = 0;
        for _ in 0..20_000 {
            e.step();
            let r = reader.read().unwrap();
            worst = worst.max(r.stale - last);
            last = r.stale;
        }
        s2.store(true, Ordering::Release);
        worst
    });
    while !stop.load(Ordering::Acquire) {
        let _ = host.inject(tr, Ev::off(Occurrence(12345)));
    }
    let worst = audio.join().unwrap();
    assert!(
        worst <= 2,
        "one step consumed {worst} commands from a ring of 2"
    );
}

#[test]
fn a10_d2_a_cue_at_or_beyond_the_horizon_is_refused() {
    let song = band(0, |_, _| {});
    let (mut host, mut e) = Host::new(&Config::default()).unwrap();
    assert_eq!(
        host.seek_at(&song, at(0), SongFrame(u64::MAX)),
        Err(Refusal::Horizon)
    );
    assert_eq!(
        host.seek_at(&song, at(0), SongFrame(HORIZON)),
        Err(Refusal::Horizon)
    );
    assert_eq!(
        host.seek_at(&song, at(HORIZON), SongFrame(0)),
        Err(Refusal::Horizon)
    );
    assert_eq!(host.seek_at(&song, at(0), SongFrame(HORIZON - 1)), Ok(()));
    e.step();
    assert_eq!(host.continue_at(&song, at(HORIZON)), Err(Refusal::Horizon));
    // The accepted seek's first quantum would take the song past the horizon: it faults.
    assert_eq!(host.read().map(|r| r.faults), Some(fault::FRAME_OVERFLOW));
}

#[test]
fn a11_a_song_at_another_rate_is_refused() {
    let song_at = |rate| {
        let map = TempoMap::anchored(
            rate,
            (Beat::ZERO, SongFrame(0)),
            &[(Beat::ZERO, Tempo::hold(120_000).unwrap())],
        )
        .unwrap();
        let mut s = SongBuilder::new(map);
        let t = s.add_as(NodeId(1), tone());
        s.output(t, 0, 0);
        s.note(t, note(1, Beat::ZERO, Beat::whole(4), 440.0));
        s.build().unwrap()
    };
    let (mut host, mut e) = start(&song_at(48_000));
    let mut out = Vec::new();
    run(&mut e, 4, &mut out);
    assert_eq!(
        host.continue_at(&song_at(96_000), at(4 * Q as u64)),
        Err(Refusal::Rate)
    );
    assert_eq!(host.continue_at(&song_at(48_000), at(4 * Q as u64)), Ok(()));
}

#[test]
fn b1_a_continuation_through_the_public_api_cannot_cross_the_transport() {
    let song = looped(Turn::Hold, Beat::whole(1));
    let straight = render_q(&song, 2_000);
    let (mut host, mut e) = start(&song);
    let mut out = Vec::new();
    run(&mut e, 1_200, &mut out); // past two turns
    let land = 1_200 * Q as u64;
    assert_eq!(host.continue_at(&song, at(land)), Ok(()));
    run(&mut e, 800, &mut out);
    assert_eq!(
        out, straight,
        "a no-op continuation built with the public API changed the output"
    );
}

#[test]
fn b3_inject_refuses_an_unplayable_hit_a_bad_velocity_and_a_bad_value() {
    let song = band(0, |_, _| {});
    let t: NodeRef<Tone> = SongBuilder::new(map(0)).add_as(NodeId(2), tone());
    let (mut host, _e) = start(&song);
    assert_eq!(
        host.inject(t, Ev::on(Hit(f32::NAN), 0.5))
            .map_err(|b| b.why),
        Err(Refusal::Unplayable)
    );
    assert_eq!(
        host.inject(t, Ev::on(Hit(220.0), f32::NAN))
            .map_err(|b| b.why),
        Err(Refusal::Velocity)
    );
    assert_eq!(
        host.inject(t, Ev::on(Hit(220.0), 1.5)).map_err(|b| b.why),
        Err(Refusal::Velocity)
    );
    let occ = Occurrence(1);
    assert_eq!(
        host.inject(t, Ev::set(occ, Tone::PITCH, f32::NAN))
            .map_err(|b| b.why),
        Err(Refusal::Port)
    );
    assert_eq!(
        host.inject(t, Ev::set(occ, Tone::PITCH, 9_000.0))
            .map_err(|b| b.why),
        Err(Refusal::Port)
    );
    assert_eq!(
        host.inject(t, Ev::set(occ, Tone::LEVEL, 1.0))
            .map_err(|b| b.why),
        Err(Refusal::Port),
        "a node-scope port"
    );
    let forged = Port::<Tone, Hz>::new(Tone::PITCH.index());
    assert_eq!(
        host.inject(t, Ev::set(occ, forged, 1.0)).map_err(|b| b.why),
        Err(Refusal::Port),
        "the wrong unit"
    );
    let missing = Port::<Tone, Cents>::new(999);
    assert_eq!(
        host.inject(t, Ev::set(occ, missing, 1.0))
            .map_err(|b| b.why),
        Err(Refusal::Port),
        "a port it lacks"
    );
    assert!(host.inject(t, Ev::set(occ, Tone::PITCH, 100.0)).is_ok());
}

#[derive(Clone, PartialEq)]
struct Quiet {
    level: f32,
}
impl std::fmt::Debug for Quiet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Quiet") // leaves out its level, as a buffer-carrying recipe might
    }
}
kind!(Quiet {
    hit: NoNotes,
    ports: {},
    shape: |_| Shape {
        audio_out: 1,
        ..Shape::default()
    },
    make: |q, _| QuietNode(q.level),
    playable: |_| true,
});
struct QuietNode(f32);
impl Node for QuietNode {
    fn reset(&mut self) {}
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        cx.output(0).fill(self.0);
        Activity::Advance
    }
}
#[test]
fn b4_a_recipe_change_its_debug_print_hides_is_not_kept() {
    let song = |level| {
        let mut s = SongBuilder::new(map(0));
        let q = s.add_as(NodeId(1), Quiet { level });
        s.output(q, 0, 0);
        s.build().unwrap()
    };
    let (mut host, mut e) = start(&song(0.2));
    let mut out = Vec::new();
    run(&mut e, 4, &mut out);
    assert_eq!(host.continue_at(&song(0.9), at(4 * Q as u64)), Ok(()));
    run(&mut e, 20, &mut out);
    assert_eq!(out[out.len() - 1], 0.9, "the old recipe's box was kept");
}

#[test]
fn b4_a_moved_note_is_struck_again() {
    let (t, log) = trace();
    let a = trace_song(&t, &[(1, Beat::ZERO, Beat::whole(4))], |_, _| {});
    let moved = trace_song(&t, &[(1, b(1, 2), Beat::whole(4))], |_, _| {});
    let (mut host, mut e) = start(&a);
    let mut out = Vec::new();
    run(&mut e, 400, &mut out);
    let land = 400 * Q as u64;
    assert_eq!(host.continue_at(&moved, at(land)), Ok(()));
    run(&mut e, 2, &mut out);
    let ons = log
        .lock()
        .unwrap()
        .iter()
        .filter(|s| matches!(s, Seen::On(..)))
        .count();
    assert_eq!(
        ons, 2,
        "a moved note continued instead of being struck again"
    );
    // The same note with another hit is another note too; the same note continues.
    let mut s = SongBuilder::new(map(0));
    let n = s.add_as(NodeId(1), t.clone());
    s.output(n, 0, 0);
    s.note(
        n,
        Note::new(b(1, 2), Beat::whole(4), Hit(330.0)).id(NoteId(1)),
    );
    let rehit = s.build().unwrap();
    assert_eq!(host.continue_at(&rehit, at(land + 64)), Ok(()));
    assert_eq!(host.continue_at(&rehit, at(land + 128)), Ok(()));
    run(&mut e, 4, &mut out);
    let ons = log
        .lock()
        .unwrap()
        .iter()
        .filter(|s| matches!(s, Seen::On(..)))
        .count();
    assert_eq!(
        ons, 3,
        "a note with another hit continued, or an equal one was struck again"
    );
}

#[test]
fn b7_a_torn_page_is_detected() {
    let song = band(0, |_, _| {});
    let (host, mut e) = start(&song);
    e.step();
    let mut r = host.read().unwrap();
    assert!(r.coherent());
    r.faults ^= 1;
    assert!(
        !r.coherent(),
        "a page torn in its faults word passed the check"
    );
}

/// Reads an input it does not have.
#[derive(Debug, Clone, PartialEq)]
struct Misuse;
kind!(Misuse {
    hit: NoNotes,
    ports: {},
    shape: |_| Shape {
        audio_out: 1,
        ..Shape::default()
    },
    make: |_, _| MisuseNode,
    playable: |_| true,
});
struct MisuseNode;
impl Node for MisuseNode {
    fn reset(&mut self) {}
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let _ = cx.input(3);
        Activity::Advance
    }
}
#[test]
fn b8_a_missing_input_faults_visibly() {
    let mut s = SongBuilder::new(map(0));
    let m = s.add_as(NodeId(1), Misuse);
    s.output(m, 0, 0);
    let (host, mut e) = start(&s.build().unwrap());
    e.step();
    assert_ne!(
        host.read().unwrap().faults,
        0,
        "a node read a missing input with no fault"
    );
}

/// Counts every node it builds.
static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
#[derive(Debug, Clone, PartialEq)]
struct Counted;
kind!(Counted {
    hit: Hit,
    ports: {},
    shape: |_| Shape {
        audio_out: 1,
        ..Shape::default()
    },
    make: |_, p| {
        MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Voices::new(
            &Tone {
                attack: 10,
                release: 10,
                cap: None,
            },
            p,
        )
    },
    playable: |_| true,
});

#[test]
fn t2_a_notes_only_successor_builds_no_node() {
    let song = |hz| {
        let mut s = SongBuilder::new(map(0));
        let c = s.add_as(NodeId(1), Counted);
        s.output(c, 0, 0);
        s.note(
            c,
            Note::new(Beat::ZERO, Beat::whole(1), Hit(hz)).id(NoteId(1)),
        );
        s.build().unwrap()
    };
    let (a, b2) = (song(220.0), song(330.0));
    let (mut host, mut e) = start(&a);
    let mut out = Vec::new();
    run(&mut e, 2, &mut out);
    let before = MADE.load(std::sync::atomic::Ordering::Relaxed);
    assert_eq!(host.continue_at(&b2, at(2 * Q as u64)), Ok(()));
    let built = MADE.load(std::sync::atomic::Ordering::Relaxed) - before;
    assert_eq!(built, 0, "a notes-only successor built {built} node(s)");
}

#[test]
fn t1_a_gain_line_has_the_expected_shape() {
    let mut s = SongBuilder::new(map(0));
    let dc = s.add_as(NodeId(1), Dc);
    let fx = s.add_as(NodeId(2), Thru);
    s.audio(dc, 0, fx, 0);
    s.output(fx, 0, 0);
    s.bind(
        fx,
        Thru::GAIN,
        Curve::new([(Beat::ZERO, 0.0), (Beat::whole(1), 1.0)]),
    );
    let out = render_q(&s.build().unwrap(), 400);
    for (i, y) in out.iter().enumerate().take(24_000) {
        let want = i as f64 / 24_000.0;
        assert!(
            (f64::from(*y) - want).abs() < 1e-6,
            "frame {i}: {y} vs {want}"
        );
    }
    assert!(out[24_000..].iter().all(|&y| y == 1.0));
}

#[test]
fn t3_two_channels_pull_interleaved() {
    let mut s = SongBuilder::new(map(0));
    let dc = s.add_as(NodeId(1), Dc);
    let t = s.add_as(NodeId(2), tone());
    s.output(dc, 0, 1);
    s.output(t, 0, 0);
    s.note(t, note(1, Beat::ZERO, Beat::whole(1), 440.0));
    let song = s.build().unwrap();
    let both = render(&song, 1_000, 2).unwrap();
    let (_h, mut e) = start(&song);
    let mut left = Vec::new();
    for _ in 0..16 {
        left.extend_from_slice(&e.step()[0]);
    }
    for (i, f) in both.chunks(2).enumerate() {
        assert_eq!(f[0], left[i]);
        assert_eq!(f[1], 1.0);
    }
}

// Round 2 review: each test failed at 5f04388b6.

/// `n` frames as beats at 120 bpm (24,000 frames a beat), exactly.
fn frames(n: i64) -> Beat {
    b(n, 24_000)
}

#[test]
fn f1_a_note_kept_across_every_turn_is_counted_through_the_loop() {
    let (t, log) = trace();
    let mut s = SongBuilder::new(map(0));
    let n = s.add_as(NodeId(1), t.clone());
    s.output(n, 0, 0);
    // 16 notes from before a Hold loop [4096, 4224) that cover its end: the
    // engine keeps them across every turn.
    for i in 0..16 {
        s.note(
            n,
            Note::new(frames(128 * i64::from(i)), frames(4_288), Hit(220.0)).id(NoteId(i)),
        );
    }
    // One note struck on every pass and held 1,920 frames past each turn.
    s.note(
        n,
        Note::new(frames(4_096), frames(2_048), Hit(330.0)).id(NoteId(99)),
    );
    s.looped(frames(4_096), frames(4_224), Turn::Hold);
    let song = s.build().unwrap();
    // By frame 4,608 all 16 are held, and so are five passes' strikes.
    assert!(song.pools()[0] >= 21, "pool {}", song.pools()[0]);
    let (mut host, mut e) = Host::new(&Config {
        injected: 0,
        ..Config::default()
    })
    .unwrap();
    assert_eq!(host.seek_at(&song, at(0), SongFrame(0)), Ok(()));
    let mut out = Vec::new();
    run(&mut e, 73, &mut out);
    let ons = log
        .lock()
        .unwrap()
        .iter()
        .filter(|s| matches!(s, Seen::On(..)))
        .count();
    assert_eq!(ons, 21, "the fifth strike in the loop was lost");
    assert_eq!(host.read().map(|r| r.faults & fault::TABLE_FULL), Some(0));
}

fn injected_trace(injected: usize) -> (Host, Engine, NodeRef<Trace>, Arc<Mutex<Vec<Seen>>>) {
    let (t, log) = trace();
    let song = trace_song(&t, &[], |_, _| {});
    let tr: NodeRef<Trace> = SongBuilder::new(map(0)).add_as(NodeId(1), t.clone());
    let (mut host, e) = Host::new(&Config {
        injected,
        ..Config::default()
    })
    .unwrap();
    assert_eq!(host.seek_at(&song, at(0), SongFrame(0)), Ok(()));
    (host, e, tr, log)
}

#[test]
fn f2_a_full_injected_bank_can_release_and_replace_in_one_quantum() {
    let (mut host, mut e, tr, log) = injected_trace(1);
    let mut out = Vec::new();
    let a = host.inject(tr, Ev::on(Hit(300.0), 0.5)).unwrap();
    run(&mut e, 1, &mut out);
    assert!(host.inject(tr, Ev::off(a)).is_ok());
    let b2 = host.inject(tr, Ev::on(Hit(400.0), 0.5)).unwrap();
    run(&mut e, 2, &mut out);
    let struck = log
        .lock()
        .unwrap()
        .iter()
        .any(|s| matches!(s, Seen::On(o, ..) if *o == b2));
    assert!(struck, "the replacing note never sounded");
    assert_eq!(host.read().map(|r| (r.faults, r.refused)), Some((0, 0)));
}

#[test]
fn f2_a_cancelled_strike_leaves_no_value_behind() {
    let (mut host, mut e, tr, log) = injected_trace(1);
    let mut out = Vec::new();
    let a = host.inject(tr, Ev::on(Hit(300.0), 0.5)).unwrap();
    assert!(host.inject(tr, Ev::set(a, Trace::TPITCH, 100.0)).is_ok());
    assert!(host.inject(tr, Ev::off(a)).is_ok());
    let b2 = host.inject(tr, Ev::on(Hit(400.0), 0.5)).unwrap();
    assert!(host.inject(tr, Ev::set(b2, Trace::TPITCH, 300.0)).is_ok());
    run(&mut e, 2, &mut out);
    let log = log.lock().unwrap();
    assert!(
        !log.iter()
            .any(|s| matches!(s, Seen::On(o, ..) | Seen::Off(o, ..) if *o == a))
    );
    let value = log.iter().find_map(|s| match *s {
        Seen::On(o, _, v) if o == b2 => Some(v),
        _ => None,
    });
    assert_eq!(value, Some(300.0), "the replacing note lost its value");
    assert_eq!(host.read().map(|r| r.faults), Some(0));
}

#[test]
fn f4_values_and_steps_at_the_top_of_time_neither_overflow_nor_run_past_it() {
    assert_eq!(Value::of(&[(0, 0.0)], i64::MAX, 64).at(63), 0.0);
    let line = [(0, 0.0), (10, 1.0)];
    assert_eq!(Value::of(&line, i64::MIN, 64).at(63), 0.0);
    assert_eq!(Value::of(&line, i64::MAX - 3, 64).at(63), 1.0);
    let song = band(0, |_, _| {});
    let (mut host, mut e) = start(&song);
    assert_eq!(host.seek_at(&song, at(0), SongFrame(HORIZON - 100)), Ok(()));
    let mut out = Vec::new();
    run(&mut e, 4, &mut out);
    let r = host.read().unwrap();
    assert_ne!(
        r.faults & fault::FRAME_OVERFLOW,
        0,
        "the song ran past the horizon: {r:?}"
    );
    // A seek back brings the song back.
    assert_eq!(host.seek_at(&song, at(4 * Q as u64), SongFrame(0)), Ok(()));
    let mut back = Vec::new();
    run(&mut e, 200, &mut back);
    assert!(peak(&back) > 0.05);
}

#[test]
fn f5_a_bent_note_continues_across_a_tempo_change_and_two_curves_that_round_alike_differ() {
    let bent = |t: &Trace, mbpm: u32, bend: Curve<Cents>| {
        let map = TempoMap::anchored(
            RATE,
            (Beat::ZERO, SongFrame(0)),
            &[(Beat::ZERO, Tempo::hold(mbpm).unwrap())],
        )
        .unwrap();
        let mut s = SongBuilder::new(map);
        let n = s.add_as(NodeId(1), t.clone());
        s.output(n, 0, 0);
        s.note(
            n,
            Note::new(Beat::ZERO, Beat::whole(4), Hit(220.0))
                .id(NoteId(1))
                .curve(Trace::TPITCH, bend),
        );
        s.build().unwrap()
    };
    let up = || Curve::new([(Beat::ZERO, 0.0), (Beat::whole(2), 1_200.0)]);
    let (t, log) = trace();
    let (mut host, mut e) = start(&bent(&t, 120_000, up()));
    let mut out = Vec::new();
    run(&mut e, 375, &mut out);
    assert_eq!(
        host.continue_at(&bent(&t, 60_000, up()), at(24_000)),
        Ok(())
    );
    run(&mut e, 2, &mut out);
    let ons = log
        .lock()
        .unwrap()
        .iter()
        .filter(|s| matches!(s, Seen::On(..)))
        .count();
    assert_eq!(
        ons, 1,
        "a note unchanged in beats was struck again after a tempo change"
    );
    // Half a frame and 0.51 frames both round to frame 1, but are not the same curve.
    let (t, log) = trace();
    let near = |d| Curve::new([(Beat::ZERO, 0.0), (b(1, d), 100.0)]);
    let (mut host, mut e) = start(&bent(&t, 120_000, near(48_000)));
    let mut out = Vec::new();
    run(&mut e, 10, &mut out);
    assert_eq!(
        host.continue_at(&bent(&t, 120_000, near(47_000)), at(640)),
        Ok(())
    );
    run(&mut e, 2, &mut out);
    let ons = log
        .lock()
        .unwrap()
        .iter()
        .filter(|s| matches!(s, Seen::On(..)))
        .count();
    assert_eq!(
        ons, 2,
        "two authored curves that round alike were taken as one"
    );
}

#[test]
fn f3_an_absurd_config_or_transition_is_refused_not_a_panic() {
    let song = band(0, |_, _| {});
    let absurd = Config {
        injected: usize::MAX,
        ..Config::default()
    };
    assert_eq!(Host::new(&absurd).err(), Some(Refusal::Config));
    // Legal on its own, but the tables a plan needs would pass the limit.
    let big = Config {
        injected: TABLE_LIMIT,
        ..Config::default()
    };
    let (mut host, _e) = Host::new(&big).unwrap();
    let before = host.credit();
    assert_eq!(
        host.seek_at(&song, at(0), SongFrame(0)),
        Err(Refusal::Capacity)
    );
    assert_eq!(host.credit(), before);
    assert_eq!(
        host.continue_at(&song, at(0)),
        Err(Refusal::NoPlan),
        "no plan was taken as sent"
    );
}

#[test]
fn small_a_config_with_no_channels_is_refused() {
    let none = Config {
        channels: 0,
        ..Config::default()
    };
    assert_eq!(Host::new(&none).err(), Some(Refusal::Config));
}

// Slice 1b: graph power. Stand-in nodes for modulation, latency and feedback.

/// A deterministic broadband signal: a hash of the engine frame, in `-1..1`.
fn noise_at(f: u64) -> f32 {
    let mut x = f.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x5851_f42d_4c95_7f2d;
    x ^= x >> 29;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 32;
    (x >> 40) as f32 / (1u64 << 23) as f32 - 1.0
}

#[derive(Debug, Clone, PartialEq)]
struct Noise;
kind!(Noise {
    hit: NoNotes,
    ports: {},
    shape: |_| Shape {
        audio_out: 1,
        ..Shape::default()
    },
    make: |_, _| NoiseNode,
    playable: |_| true,
});
struct NoiseNode;
impl Node for NoiseNode {
    fn reset(&mut self) {}
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let now = cx.now().0;
        for (i, o) in cx.output(0).iter_mut().enumerate() {
            *o = noise_at(now + i as u64);
        }
        Activity::Advance
    }
}

/// 1.0 on engine frame `at`, silence elsewhere.
#[derive(Debug, Clone, PartialEq)]
struct Pulse {
    at: u64,
}
kind!(Pulse {
    hit: NoNotes,
    ports: {},
    shape: |_| Shape {
        audio_out: 1,
        ..Shape::default()
    },
    make: |p, _| PulseNode(p.at),
    playable: |_| true,
});
struct PulseNode(u64);
impl Node for PulseNode {
    fn reset(&mut self) {}
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let now = cx.now().0;
        for (i, o) in cx.output(0).iter_mut().enumerate() {
            *o = if now + i as u64 == self.0 { 1.0 } else { 0.0 };
        }
        Activity::Advance
    }
}

/// Its input `frames` frames late, and it says so: latency `frames`.
#[derive(Debug, Clone, PartialEq)]
struct Late {
    frames: u32,
}
kind!(Late {
    hit: NoNotes,
    ports: {},
    shape: |l| Shape {
        audio_in: 1,
        audio_out: 1,
        latency: l.frames,
        ..Shape::default()
    },
    make: |l, _| LateNode {
        ring: vec![0.0; l.frames as usize],
        pos: 0
    },
    playable: |_| true,
});
struct LateNode {
    ring: Vec<f32>,
    pos: usize,
}
impl Node for LateNode {
    fn reset(&mut self) {
        self.ring.fill(0.0);
        self.pos = 0;
    }
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let input = cx.input(0);
        let n = self.ring.len();
        for (o, &x) in cx.output(0).iter_mut().zip(input) {
            *o = std::mem::replace(&mut self.ring[self.pos], x);
            self.pos = (self.pos + 1) % n;
        }
        Activity::Advance
    }
}

/// A three-tap smoothing filter: `0.25 x[t] + 0.5 x[t-1] + 0.25 x[t-2]`.
#[derive(Debug, Clone, PartialEq)]
struct Fir;
kind!(Fir {
    hit: NoNotes,
    ports: {},
    shape: |_| Shape {
        audio_in: 1,
        audio_out: 1,
        ..Shape::default()
    },
    make: |_, _| FirNode([0.0; 2]),
    playable: |_| true,
});
struct FirNode([f32; 2]);
fn fir(x: f32, s: &mut [f32; 2]) -> f32 {
    let y = 0.25 * x + 0.5 * s[0] + 0.25 * s[1];
    *s = [x, s[0]];
    y
}
impl Node for FirNode {
    fn reset(&mut self) {
        self.0 = [0.0; 2];
    }
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let input = cx.input(0);
        for (o, &x) in cx.output(0).iter_mut().zip(input) {
            *o = fir(x, &mut self.0);
        }
        Activity::Advance
    }
}

/// Writes its ports to its output: `V` per sample plus `B` once a quantum.
#[derive(Debug, Clone, PartialEq)]
struct Probe;
kind!(Probe {
    hit: NoNotes,
    ports: {
        V: Ratio = Audio(-1000.0, 1000.0, 0.25),
        B: Ratio = Block(-1000.0, 1000.0, 0.5),
    },
    shape: |_| Shape { audio_out: 1, ..Shape::default() },
    make: |_, _| ProbeNode,
    playable: |_| true,
});
struct ProbeNode;
impl Node for ProbeNode {
    fn reset(&mut self) {}
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let (v, b) = (cx.value(Probe::V), cx.value(Probe::B));
        for (i, o) in cx.output(0).iter_mut().enumerate() {
            *o = v.at(i) + b.at(i);
        }
        Activity::Advance
    }
}

/// A sine at `hz` on its audio output and its modulation output.
#[derive(Debug, Clone, PartialEq)]
struct Sine {
    hz: f64,
}
kind!(Sine {
    hit: NoNotes,
    ports: {},
    mods: { WAVE: (-1.0, 1.0) },
    shape: |_| Shape { audio_out: 1, ..Shape::default() },
    make: |s, p| SineNode { inc: s.hz / f64::from(p.rate), phase: 0.0 },
    playable: |_| true,
});
struct SineNode {
    inc: f64,
    phase: f64,
}
impl SineNode {
    fn next(&mut self) -> f32 {
        let x = (self.phase * std::f64::consts::TAU).sin() as f32;
        self.phase = (self.phase + self.inc).fract();
        x
    }
}
impl Node for SineNode {
    fn reset(&mut self) {
        self.phase = 0.0;
    }
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let n = cx.frames();
        let mut x = [0.0f32; Q];
        for v in x.iter_mut().take(n) {
            *v = self.next();
        }
        cx.output(0).copy_from_slice(&x[..n]);
        cx.mod_out(Sine::WAVE).copy_from_slice(&x[..n]);
        Activity::Advance
    }
}

/// A sine whose frequency port is read per sample.
#[derive(Debug, Clone, PartialEq)]
struct Carrier;
kind!(Carrier {
    hit: NoNotes,
    ports: { FREQ: Hz = Audio(0.0, 4000.0, 440.0) },
    shape: |_| Shape { audio_out: 1, ..Shape::default() },
    make: |_, p| CarrierNode { rate: f64::from(p.rate), phase: 0.0 },
    playable: |_| true,
});
struct CarrierNode {
    rate: f64,
    phase: f64,
}
impl CarrierNode {
    fn next(&mut self, hz: f32) -> f32 {
        let y = (self.phase * std::f64::consts::TAU).sin() as f32;
        self.phase = (self.phase + f64::from(hz) / self.rate).fract();
        y
    }
}
impl Node for CarrierNode {
    fn reset(&mut self) {
        self.phase = 0.0;
    }
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let f = cx.value(Carrier::FREQ);
        for (i, o) in cx.output(0).iter_mut().enumerate() {
            *o = self.next(f.at(i));
        }
        Activity::Advance
    }
}

/// The same frequency modulation inside one node: the modulator computed here
/// and mapped onto `lo..hi` by the formula a port mapping states.
#[derive(Debug, Clone, PartialEq)]
struct FmRef {
    hz: f64,
    lo: f32,
    hi: f32,
}
kind!(FmRef {
    hit: NoNotes,
    ports: {},
    shape: |_| Shape {
        audio_out: 1,
        ..Shape::default()
    },
    make: |r, p| FmRefNode {
        modulator: SineNode {
            inc: r.hz / f64::from(p.rate),
            phase: 0.0
        },
        carrier: CarrierNode {
            rate: f64::from(p.rate),
            phase: 0.0
        },
        lo: r.lo,
        hi: r.hi,
    },
    playable: |_| true,
});
struct FmRefNode {
    modulator: SineNode,
    carrier: CarrierNode,
    lo: f32,
    hi: f32,
}
impl Node for FmRefNode {
    fn reset(&mut self) {}
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let (s0, s1) = (-1.0f32, 1.0f32);
        for o in cx.output(0).iter_mut() {
            let x = self.modulator.next();
            // The mapping law: in f64, then narrowed.
            let (lo, hi) = (f64::from(self.lo), f64::from(self.hi));
            let (x, s0, s1) = (f64::from(x), f64::from(s0), f64::from(s1));
            let hz = (lo + (x - s0) * ((hi - lo) / (s1 - s0))).clamp(0.0, 4000.0) as f32;
            *o = self.carrier.next(hz);
        }
        Activity::Advance
    }
}

/// An edit of a song with a probe and a sine.
type ProbeEdit<'a> = &'a dyn Fn(&mut SongBuilder, NodeRef<Probe>, NodeRef<Sine>);

fn one(song: &Song, quanta: usize) -> Vec<f32> {
    render_q(song, quanta)
}

#[test]
fn a_constant_from_any_source_equals_the_static_value() {
    // Probe::V at its default (0.25) and Probe::B at its default (0.5): the reference.
    let song = |edit: ProbeEdit| {
        let mut s = SongBuilder::new(map(0));
        let p = s.add_as(NodeId(1), Probe);
        let sine = s.add_as(NodeId(2), Sine { hz: 300.0 });
        s.output(p, 0, 0);
        s.output(sine, 0, 1);
        edit(&mut s, p, sine);
        s.build().unwrap()
    };
    let plain = one(&song(&|_, _, _| {}), 200);
    let sources: [(&str, ProbeEdit); 5] = [
        ("curve", &|s, p, _| {
            let flat = Curve::new([(Beat::ZERO, 0.25), (Beat::whole(1), 0.25)]);
            s.bind(p, Probe::V, flat);
            s.bind(p, Probe::B, Curve::constant(0.5));
        }),
        ("oscillator", &|s, p, _| {
            let once = [(Beat::ZERO, Beat::whole(1))];
            s.bind(
                p,
                Probe::V,
                Source::lfo(Lfo::new(Wave::Sine, once), Map::onto(0.25, 0.25)),
            );
            s.bind(
                p,
                Probe::B,
                Source::lfo(Lfo::new(Wave::Saw, once), Map::onto(0.5, 0.5)),
            );
        }),
        ("live word", &|s, p, _| {
            s.bind(p, Probe::V, Source::live(0, Map::onto(0.25, 0.25)));
            s.bind(p, Probe::B, Source::live(1, Map::onto(0.5, 0.5)));
        }),
        ("audio edge", &|s, p, sine| {
            s.modulate(sine, Tap::Audio(0), p, Probe::V, Map::onto(0.25, 0.25))
        }),
        ("modulation edge", &|s, p, sine| {
            s.modulate(sine, Sine::WAVE, p, Probe::B, Map::onto(0.5, 0.5))
        }),
    ];
    for (name, edit) in sources {
        assert_eq!(one(&song(edit), 200), plain, "a constant {name}");
    }
}

/// Everything at once: voices with bends through a latent path and a dry one,
/// summed, through a 16-frame feedback comb, with an oscillator on the sum's
/// gain and a modulator driving a carrier, all to channel 0.
fn rig(shift: u64) -> Song {
    let mut s = SongBuilder::new(map(shift));
    let t = s.add_as(NodeId(1), tone());
    let late = s.add_as(NodeId(2), Late { frames: 7 });
    let dry = s.add_as(NodeId(3), Thru);
    let sum = s.add_as(NodeId(4), Thru);
    let fir = s.add_as(NodeId(5), Fir);
    let fb = s.add_as(NodeId(6), Thru);
    let d = s.add_as(NodeId(7), Delay { frames: 16 });
    let m = s.add_as(NodeId(8), Sine { hz: 3.0 });
    let c = s.add_as(NodeId(9), Carrier);
    let probe = s.add_as(NodeId(10), Probe);
    s.audio(t, 0, late, 0);
    s.audio(t, 0, dry, 0);
    s.audio(late, 0, sum, 0);
    s.audio(dry, 0, sum, 0);
    s.audio(d, 0, sum, 0);
    s.audio(sum, 0, fir, 0);
    s.audio(fir, 0, fb, 0);
    s.audio(fb, 0, d, 0);
    s.bind(fb, Thru::GAIN, Curve::constant(0.6));
    s.bind(
        sum,
        Thru::GAIN,
        Source::lfo(
            Lfo::new(
                Wave::Triangle,
                [(Beat::ZERO, b(1, 2)), (Beat::whole(1), b(1, 3))],
            ),
            Map::onto(0.5, 1.0),
        ),
    );
    s.modulate(m, Sine::WAVE, c, Carrier::FREQ, Map::onto(200.0, 300.0));
    s.bind(probe, Probe::B, Curve::constant(0.0));
    s.output(sum, 0, 0);
    s.output(c, 0, 0);
    s.output(probe, 0, 0);
    chord(&mut s, t);
    let bend = Curve::new([
        (Beat::ZERO, 0.0),
        (b(1, 2), 200.0),
        (Beat::whole(1), -150.0),
    ]);
    s.note(t, note(4, b(1, 3), b(3, 2), 440.0).curve(Tone::PITCH, bend));
    s.build().unwrap()
}

#[test]
fn with_every_feature_in_play_twice_is_bit_equal_and_caller_buffers_do_not_matter() {
    let song = rig(0);
    let (a, z) = (one(&song, 800), one(&song, 800));
    assert_eq!(a, z);
    assert!(a.iter().all(|x| x.is_finite()) && peak(&a) > 0.1);
    let whole = render(&song, 51_200, 1).unwrap();
    assert_eq!(whole, a);
    for size in [1usize, 64, 199, 256, 1000] {
        let (_h, e) = start(&song);
        let mut r = Render::new(e);
        let mut out = vec![0.0; 51_200];
        for chunk in out.chunks_mut(size) {
            r.pull(chunk, 1);
        }
        assert_eq!(out, whole, "caller buffer {size}");
    }
}

#[test]
fn r1_t4_every_song_clock_feature_shifted_by_k_frames_shifts_its_output_by_exactly_k() {
    // The rig without its modulator and carrier: they run on the engine clock
    // from frame 0, so they do not move with the song.
    let shifted_of = |shift: u64| {
        let mut s = SongBuilder::new(map(shift));
        let t = s.add_as(NodeId(1), tone());
        let late = s.add_as(NodeId(2), Late { frames: 7 });
        let dry = s.add_as(NodeId(3), Thru);
        let sum = s.add_as(NodeId(4), Thru);
        let fir = s.add_as(NodeId(5), Fir);
        let fb = s.add_as(NodeId(6), Thru);
        let d = s.add_as(NodeId(7), Delay { frames: 16 });
        s.audio(t, 0, late, 0);
        s.audio(t, 0, dry, 0);
        s.audio(late, 0, sum, 0);
        s.audio(dry, 0, sum, 0);
        s.audio(d, 0, sum, 0);
        s.audio(sum, 0, fir, 0);
        s.audio(fir, 0, fb, 0);
        s.audio(fb, 0, d, 0);
        s.bind(fb, Thru::GAIN, Curve::constant(0.6));
        s.bind(
            sum,
            Thru::GAIN,
            Source::lfo(
                Lfo::new(
                    Wave::Triangle,
                    [(Beat::ZERO, b(1, 2)), (Beat::whole(1), b(1, 3))],
                ),
                Map::onto(0.5, 1.0),
            ),
        );
        s.output(sum, 0, 0);
        chord(&mut s, t);
        let bend = Curve::new([
            (Beat::ZERO, 0.0),
            (b(1, 2), 200.0),
            (Beat::whole(1), -150.0),
        ]);
        s.note(t, note(4, b(1, 3), b(3, 2), 440.0).curve(Tone::PITCH, bend));
        s.build().unwrap()
    };
    let base = one(&shifted_of(0), 800);
    assert!(peak(&base) > 0.1);
    for k in [1usize, 17, 63] {
        let shifted = one(&shifted_of(k as u64), 800);
        assert!(shifted[..k].iter().all(|&x| x == 0.0));
        let d = shifted[k..].iter().zip(&base).position(|(a, b)| a != b);
        assert!(d.is_none(), "k = {k}: first difference at {d:?}");
    }
}

#[test]
fn a_gate_driven_by_a_step_curve_closes_on_frame_17_of_a_quantum() {
    let q = 40u64;
    let mut s = SongBuilder::new(map(0));
    let dc = s.add_as(NodeId(1), Dc);
    let gate = s.add_as(NodeId(2), Thru);
    s.audio(dc, 0, gate, 0);
    s.output(gate, 0, 0);
    let open = (q * Q as u64 + 16) as i64;
    s.bind(
        gate,
        Thru::GAIN,
        Curve::new([(frames(open), 1.0), (frames(open + 1), 0.0)]),
    );
    let out = one(&s.build().unwrap(), 60);
    let at = (q * Q as u64) as usize;
    assert_eq!(out[at + 16], 1.0, "frame 16 sounds");
    assert!(
        out[at + 17..].iter().all(|&x| x == 0.0),
        "silent from frame 17 on"
    );
    assert!(out[..at + 17].iter().all(|&x| x == 1.0));
}

#[test]
fn cross_node_fm_equals_the_same_modulation_inside_one_node() {
    let mut s = SongBuilder::new(map(0));
    let m = s.add_as(NodeId(1), Sine { hz: 330.0 });
    let c = s.add_as(NodeId(2), Carrier);
    s.modulate(m, Tap::Audio(0), c, Carrier::FREQ, Map::onto(300.0, 500.0));
    s.output(c, 0, 0);
    let graph = one(&s.build().unwrap(), 400);
    let mut s = SongBuilder::new(map(0));
    let r = s.add_as(
        NodeId(1),
        FmRef {
            hz: 330.0,
            lo: 300.0,
            hi: 500.0,
        },
    );
    s.output(r, 0, 0);
    let inside = one(&s.build().unwrap(), 400);
    assert_eq!(graph, inside);
    assert!(peak(&graph) > 0.5);
}

/// The oscillator's exact value at song frame `f` on a held tempo of
/// `fpb` frames a beat: phase from the integral of 1/period over beats.
fn lfo_reference(periods: &[(Beat, Beat)], fpb: i64, f: u64) -> f64 {
    let beat = b(f as i64, fpb as u32);
    let mut phase = Beat::ZERO;
    let (mut from, mut rate) = (
        periods[0].0,
        Beat::whole(1).checked_div(periods[0].1).unwrap(),
    );
    for &(at, period) in &periods[1..] {
        if at >= beat {
            break;
        }
        phase = phase
            .checked_add(rate.checked_mul(at.checked_sub(from).unwrap()).unwrap())
            .unwrap();
        (from, rate) = (at, Beat::whole(1).checked_div(period).unwrap());
    }
    phase = phase
        .checked_add(rate.checked_mul(beat.checked_sub(from).unwrap()).unwrap())
        .unwrap();
    let frac = (phase.num().rem_euclid(i64::from(phase.den()))) as f64 / f64::from(phase.den());
    (frac * std::f64::consts::TAU).sin()
}

#[test]
fn an_oscillator_is_a_function_of_the_beat_continuous_across_rate_steps_on_any_tempo() {
    // 1/2 note, then 1/4, 1/8 triplet, 1/16.
    // Changes that fall mid-cycle (phases 1.5, 3.75 and 11.7 cycles), so a
    // piece that restarted its phase would show.
    let periods = [
        (Beat::ZERO, Beat::whole(2)),
        (Beat::whole(3), Beat::whole(1)),
        (b(21, 4), b(1, 3)),
        (b(79, 10), b(1, 4)),
    ];
    for (mbpm, fpb) in [(120_000u32, 24_000i64), (90_000, 32_000)] {
        let map = TempoMap::anchored(
            RATE,
            (Beat::ZERO, SongFrame(0)),
            &[(Beat::ZERO, Tempo::hold(mbpm).unwrap())],
        )
        .unwrap();
        let mut s = SongBuilder::new(map);
        let p = s.add_as(NodeId(1), Probe);
        s.output(p, 0, 0);
        s.bind(
            p,
            Probe::V,
            Source::lfo(Lfo::new(Wave::Sine, periods), Map::onto(-1.0, 1.0)),
        );
        s.bind(p, Probe::B, Curve::constant(0.0));
        let quanta = (16 * fpb) as usize / Q;
        let out = one(&s.build().unwrap(), quanta);
        let mut worst = 0.0f64;
        for (f, &y) in out.iter().enumerate() {
            worst = worst.max((f64::from(y) - lfo_reference(&periods, fpb, f as u64)).abs());
        }
        assert!(worst < 1e-5, "{mbpm} mbpm: worst {worst}");
    }
}

#[test]
fn an_oscillator_is_continuous_across_a_tempo_ramp_and_a_seek_equals_a_fresh_engine() {
    let map = TempoMap::anchored(
        RATE,
        (Beat::ZERO, SongFrame(0)),
        &[
            (Beat::ZERO, Tempo::hold(120_000).unwrap()),
            (Beat::whole(2), Tempo::ramp(120_000, 180_000).unwrap()),
            (Beat::whole(10), Tempo::hold(180_000).unwrap()),
        ],
    )
    .unwrap();
    let mut s = SongBuilder::new(map);
    let p = s.add_as(NodeId(1), Probe);
    s.output(p, 0, 0);
    // The change falls mid-cycle, inside the ramp.
    let periods = [(Beat::ZERO, Beat::whole(1)), (b(51, 10), b(1, 4))];
    s.bind(
        p,
        Probe::V,
        Source::lfo(Lfo::new(Wave::Sine, periods), Map::onto(-1.0, 1.0)),
    );
    s.bind(p, Probe::B, Curve::constant(0.0));
    let song = s.build().unwrap();
    let out = one(&song, 3_000);
    // The fastest it may move: 4 cycles a beat at 3 beats a second.
    let bound = std::f64::consts::TAU * 12.0 / f64::from(RATE) * 1.01;
    let worst = out
        .windows(2)
        .map(|w| f64::from((w[1] - w[0]).abs()))
        .fold(0.0, f64::max);
    assert!(worst <= bound, "a jump of {worst} (bound {bound})");
    let from = 1_234 * Q as u64 + 9;
    let (_h, mut fresh) = start_at(&song, from);
    let mut there = Vec::new();
    run(&mut fresh, 200, &mut there);
    assert_eq!(there[..], out[from as usize..from as usize + 200 * Q]);
}

#[test]
fn parallel_paths_arrive_aligned_once_on_one_frame() {
    let song = |src: &dyn Fn(&mut SongBuilder) -> NodeRef<Noise>| {
        let mut s = SongBuilder::new(map(0));
        let n = src(&mut s);
        let late = s.add_as(NodeId(2), Late { frames: 7 });
        let dry = s.add_as(NodeId(3), Thru);
        let sum = s.add_as(NodeId(4), Thru);
        s.audio(n, 0, late, 0);
        s.audio(n, 0, dry, 0);
        s.audio(late, 0, sum, 0);
        s.audio(dry, 0, sum, 0);
        s.output(sum, 0, 0);
        s.build().unwrap()
    };
    let song = song(&|s| s.add_as(NodeId(1), Noise));
    assert_eq!(song.latency(), 7);
    let out = one(&song, 100);
    assert!(out[..7].iter().all(|&x| x == 0.0));
    for (t, &y) in out.iter().enumerate().skip(7) {
        assert_eq!(y, 2.0 * noise_at(t as u64 - 7), "frame {t}");
    }
    // Two paths to the output: the faster one waits for the slower one.
    let mut s = SongBuilder::new(map(0));
    let p = s.add_as(NodeId(1), Pulse { at: 100 });
    let late = s.add_as(NodeId(2), Late { frames: 30 });
    s.audio(p, 0, late, 0);
    s.output(late, 0, 0);
    s.output(p, 0, 0);
    let song = s.build().unwrap();
    assert_eq!(song.latency(), 30);
    let out = one(&song, 4);
    let hits: Vec<(usize, f32)> = out
        .iter()
        .copied()
        .enumerate()
        .filter(|&(_, y)| y != 0.0)
        .collect();
    assert_eq!(hits, [(130, 2.0)], "an impulse arrives once, on one frame");
}

/// A filtered comb: a pulse into `a = pulse + d`, `f = fir(a)`, `g = 0.9 f`,
/// `d = g` delayed `frames`; the output is `a`.
fn comb(frames: u32) -> Song {
    let mut s = SongBuilder::new(map(0));
    let p = s.add_as(NodeId(1), Pulse { at: 0 });
    let a = s.add_as(NodeId(2), Thru);
    let f = s.add_as(NodeId(3), Fir);
    let g = s.add_as(NodeId(4), Thru);
    let d = s.add_as(NodeId(5), Delay { frames });
    s.audio(p, 0, a, 0);
    s.audio(d, 0, a, 0);
    s.audio(a, 0, f, 0);
    s.audio(f, 0, g, 0);
    s.audio(g, 0, d, 0);
    s.bind(g, Thru::GAIN, Curve::constant(0.9));
    s.output(a, 0, 0);
    s.build().unwrap()
}

/// The comb's response by its recurrence, sample by sample.
fn comb_reference(frames: usize, len: usize) -> Vec<f32> {
    let (mut a, mut g) = (vec![0.0f32; len], vec![0.0f32; len]);
    let mut s = [0.0f32; 2];
    for t in 0..len {
        let d = if t >= frames { g[t - frames] } else { 0.0 };
        let p = if t == 0 { 1.0 } else { 0.0 };
        a[t] = 0.0 + p + d;
        g[t] = fir(a[t], &mut s) * 0.9;
    }
    a
}

#[test]
fn a_filtered_comb_follows_its_recurrence_in_delay_sized_slices_and_one_frame_at_a_time() {
    for frames in [16u32, 4, 100] {
        let song = comb(frames);
        let stride = song.graph().groups.iter().map(|g| g.stride).min().unwrap();
        assert_eq!(stride, (frames as usize).min(Q), "the group's slices");
        let want = comb_reference(frames as usize, 300 * Q);
        let got = one(&song, 300);
        let d = got.iter().zip(&want).position(|(x, y)| x != y);
        assert!(
            d.is_none(),
            "{frames}-frame comb: first difference at {d:?}"
        );
        let (_h, mut e) = start(&song);
        e.feedback_stride(1);
        let mut single = Vec::new();
        run(&mut e, 300, &mut single);
        assert_eq!(single, got, "{frames}-frame comb one frame at a time");
        assert!(peak(&got[(frames as usize)..]) > 0.05);
    }
}

/// A kick and snare pattern on a tracing node, its kicks sent by an onset
/// edge to a second tracing node.
fn drums(
    t: &Trace,
    ducker: &Trace,
    kicks: &[i64],
    snares: &[i64],
    edit: impl FnOnce(&mut SongBuilder),
) -> Song {
    let mut s = SongBuilder::new(map(0));
    let kit = s.add_as(NodeId(1), t.clone());
    let duck = s.add_as(NodeId(2), ducker.clone());
    s.output(kit, 0, 0);
    s.output(duck, 0, 0);
    // A kick is a hit at 110 Hz, a snare at 220 Hz.
    for &k in kicks {
        s.note(
            kit,
            Note::new(frames(k), frames(50), Hit(110.0)).id(NoteId(k as u32)),
        );
    }
    for &k in snares {
        s.note(
            kit,
            Note::new(frames(k), frames(50), Hit(220.0)).id(NoteId(10_000 + k as u32)),
        );
    }
    s.onsets(kit, duck, |h| h.0 == 110.0);
    edit(&mut s);
    s.build().unwrap()
}

fn onset_frames(log: &Arc<Mutex<Vec<Seen>>>) -> Vec<u64> {
    log.lock()
        .unwrap()
        .iter()
        .filter_map(|s| match *s {
            Seen::Onset(_, f) => Some(f),
            _ => None,
        })
        .collect()
}

#[test]
fn an_onset_edge_delivers_only_matching_starts_on_their_frames_across_turns_and_swaps() {
    let (t, _) = trace();
    let (ducker, log) = trace();
    let kicks = [17, 1_000, 2_017];
    let song = drums(&t, &ducker, &kicks, &[500, 1_517], |_| {});
    let (_h, mut e) = start(&song);
    let mut out = Vec::new();
    run(&mut e, 50, &mut out);
    assert_eq!(onset_frames(&log), kicks.map(|k| k as u64));
    // A loop over the first 1,000 frames: the kick at 17 arrives on every pass.
    log.lock().unwrap().clear();
    let looped = drums(&t, &ducker, &kicks, &[500], |s| {
        s.looped(Beat::ZERO, frames(1_000), Turn::Restrike)
    });
    let (_h, mut e) = start(&looped);
    let mut out = Vec::new();
    run(&mut e, 50, &mut out);
    assert_eq!(onset_frames(&log), [17, 1_017, 2_017, 3_017]);
    // A swap removes the kick at 2,017 before it starts and adds one on the landing frame.
    log.lock().unwrap().clear();
    let (mut host, mut e) = start(&song);
    let mut out = Vec::new();
    run(&mut e, 20, &mut out);
    let next = drums(&t, &ducker, &[17, 1_000, 1_500], &[500, 1_517], |_| {});
    assert_eq!(host.continue_at(&next, at(1_500)), Ok(()));
    run(&mut e, 30, &mut out);
    assert_eq!(onset_frames(&log), [17, 1_000, 1_500]);
    // A seek into the middle of a kick does not send its onset.
    log.lock().unwrap().clear();
    let (_h, mut e) = start_at(&song, 1_010);
    let mut out = Vec::new();
    run(&mut e, 20, &mut out);
    assert_eq!(
        onset_frames(&log),
        [1_007],
        "only the kick that starts after the seek"
    );
}

#[test]
fn a_no_op_swap_with_every_feature_in_play_is_bit_equal() {
    let song = rig(0);
    let with_block = |song: &Song| {
        let mut e = song.edit();
        let p: NodeRef<Probe> = SongBuilder::new(map(0)).add_as(NodeId(10), Probe);
        e.unbind(p, Probe::B);
        e.bind(
            p,
            Probe::B,
            Curve::new([(Beat::ZERO, 0.0), (Beat::whole(2), 0.5)]),
        );
        e.build().unwrap()
    };
    let song = with_block(&song);
    let straight = one(&song, 800);
    let (mut host, mut e) = start(&song);
    let mut out = Vec::new();
    run(&mut e, 100, &mut out);
    assert_eq!(host.continue_at(&song, at(100 * Q as u64 + 17)), Ok(()));
    run(&mut e, 700, &mut out);
    assert_eq!(out, straight);
    assert_eq!(host.read().map(|r| r.faults), Some(0));
}

#[test]
fn a_changed_edge_crossfades_at_its_destination_with_a_bounded_residual() {
    // The source that stops (id 5) comes after its destination (id 3) in the
    // new song's own order: the landing must render it first while it fades.
    let song = |from: u32| {
        let mut s = SongBuilder::new(map(0));
        let a = s.add_as(NodeId(5), Sine { hz: 220.0 });
        let z = s.add_as(NodeId(1), Sine { hz: 330.0 });
        let t = s.add_as(NodeId(3), Thru);
        if from == 1 {
            s.audio(a, 0, t, 0);
        } else {
            s.audio(z, 0, t, 0);
        }
        s.output(t, 0, 0);
        s.build().unwrap()
    };
    let (one_a, one_z) = (one(&song(1), 300), one(&song(2), 300));
    let land = 100 * Q + 5;
    let (mut host, mut e) = start(&song(1));
    assert_eq!(host.continue_at(&song(2), at(land as u64)), Ok(()));
    let mut out = Vec::new();
    run(&mut e, 300, &mut out);
    let mut worst = 0.0f32;
    let mut first = None;
    for (i, &y) in out.iter().enumerate() {
        let g = if i < land {
            0.0
        } else {
            ((i - land) as f32 / FADE as f32).min(1.0)
        };
        let r = (y - ((1.0 - g) * one_a[i] + g * one_z[i])).abs();
        if r > 1e-3 && first.is_none() {
            first = Some((i, y, one_a[i], one_z[i]));
        }
        worst = worst.max(r);
    }
    assert!(
        20.0 * worst.max(1e-12).log10() <= -60.0,
        "residual {worst} first {first:?}"
    );
    assert_eq!(e.fades(), 0, "the fade ended");
    assert!(peak(&out[land..land + FADE as usize]) > 0.5);
}

#[test]
fn a_seek_during_an_edge_crossfade_equals_a_fresh_engine() {
    // Both songs hold both sources; only the edge into `t` moves, so the edge
    // that stops comes from a kept node and would sound on if the seek kept it.
    let song = |noise: bool| {
        let mut s = SongBuilder::new(map(0));
        let a = s.add_as(NodeId(1), Sine { hz: 220.0 });
        let z = s.add_as(NodeId(2), Noise);
        let t = s.add_as(NodeId(3), Late { frames: 9 });
        if noise {
            s.audio(z, 0, t, 0);
        } else {
            s.audio(a, 0, t, 0);
        }
        s.output(t, 0, 0);
        s.build().unwrap()
    };
    let (first, second) = (song(false), song(true));
    let (mut host, mut e) = start(&first);
    let mut out = Vec::new();
    run(&mut e, 10, &mut out);
    assert_eq!(host.continue_at(&second, at(10 * Q as u64)), Ok(()));
    run(&mut e, 2, &mut out);
    assert!(e.fades() > 0, "mid-fade");
    let sought = 12 * Q as u64;
    assert_eq!(host.seek_at(&second, at(sought), SongFrame(5_000)), Ok(()));
    let mut after = Vec::new();
    run(&mut e, 100, &mut after);
    assert_eq!(e.fades(), 0);
    // A fresh engine whose clock starts on the same engine frame: the noise is on that clock.
    let (mut fresh_host, mut fresh) = Host::new(&Config::default()).unwrap();
    let mut skip = Vec::new();
    assert_eq!(
        fresh_host.seek_at(&second, at(sought), SongFrame(5_000)),
        Ok(())
    );
    run(&mut fresh, 12, &mut skip);
    let mut want = Vec::new();
    run(&mut fresh, 100, &mut want);
    assert_eq!(after, want);
}

#[test]
fn a_removed_delay_sounds_out_through_its_fading_edge_and_leaves_no_loop() {
    let song = |with_loop: bool| {
        let mut s = SongBuilder::new(map(0));
        let p = s.add_as(NodeId(1), Pulse { at: 0 });
        let a = s.add_as(NodeId(2), Thru);
        s.audio(p, 0, a, 0);
        s.output(a, 0, 0);
        if with_loop {
            let d = s.add_as(NodeId(3), Delay { frames: 16 });
            s.audio(a, 0, d, 0);
            s.audio(d, 0, a, 0);
        }
        s.build().unwrap()
    };
    let land = 10 * Q + 5;
    let (mut host, mut e) = start(&song(true));
    assert_eq!(host.continue_at(&song(false), at(land as u64)), Ok(()));
    let mut out = Vec::new();
    run(&mut e, 20, &mut out);
    // The reference: an impulse every 16 frames until the landing; then the
    // delay's history (silent input from the landing on) through a fading edge.
    let mut a = vec![0.0f32; out.len()];
    for t in 0..a.len() {
        let p = if t == 0 { 1.0 } else { 0.0 };
        let hist = if t >= 16 && t - 16 < land {
            a[t - 16]
        } else {
            0.0
        };
        let gain = if t < land {
            1.0
        } else {
            let left = (FADE as usize).saturating_sub(t - land) as f32;
            1.0 * left / FADE as f32
        };
        a[t] = 0.0 + p + hist * gain;
    }
    let d = out.iter().zip(&a).position(|(x, y)| x != y);
    assert!(d.is_none(), "first difference at {d:?}");
    assert!(
        out[land..].iter().any(|&x| x > 0.0 && x < 1.0),
        "the delay faded out, not cut"
    );
    assert_eq!((e.fading(), e.fades()), (0, 0));
    assert_eq!(host.read().map(|r| r.faults), Some(0));
}

#[test]
fn a_notes_only_successor_from_an_existing_song_shares_its_graph_and_builds_no_node() {
    let song = |hz| {
        let mut s = SongBuilder::new(map(0));
        let c = s.add_as(NodeId(1), Counted);
        let late = s.add_as(NodeId(2), Late { frames: 3 });
        s.audio(c, 0, late, 0);
        s.output(late, 0, 0);
        s.note(
            c,
            Note::new(Beat::ZERO, Beat::whole(1), Hit(hz)).id(NoteId(1)),
        );
        s.build().unwrap()
    };
    let first = song(220.0);
    let mut e = first.edit();
    let c: NodeRef<Counted> = SongBuilder::new(map(0)).add_as(NodeId(1), Counted);
    e.remove_note(NoteId(1));
    e.note(
        c,
        Note::new(b(1, 2), Beat::whole(1), Hit(330.0)).id(NoteId(2)),
    );
    let second = e.build().unwrap();
    assert!(
        Arc::ptr_eq(first.graph(), second.graph()),
        "the graph is shared"
    );
    let (mut host, mut eng) = start(&first);
    let mut out = Vec::new();
    run(&mut eng, 2, &mut out);
    let before = MADE.load(std::sync::atomic::Ordering::Relaxed);
    assert_eq!(host.continue_at(&second, at(2 * Q as u64)), Ok(()));
    assert_eq!(
        MADE.load(std::sync::atomic::Ordering::Relaxed),
        before,
        "no node was built"
    );
    // Changing an edge is a new graph.
    let mut e = first.edit();
    let late: NodeRef<Late> = SongBuilder::new(map(0)).add_as(NodeId(2), Late { frames: 3 });
    e.output(late, 0, 1);
    assert!(!Arc::ptr_eq(first.graph(), e.build().unwrap().graph()));
}

#[test]
fn item9_a_swap_never_cuts_a_fade() {
    let (mut host, mut e) = start(&tones(&[1, 2, 3, 4]));
    let mut out = Vec::new();
    run(&mut e, 10, &mut out);
    // Three swaps in a row inside one fade: every leaving node fades.
    assert_eq!(
        host.continue_at(&tones(&[1, 2, 3]), at(10 * Q as u64)),
        Ok(())
    );
    assert_eq!(
        host.continue_at(&tones(&[1, 2]), at(10 * Q as u64 + 30)),
        Ok(())
    );
    assert_eq!(
        host.continue_at(&tones(&[1]), at(10 * Q as u64 + 60)),
        Ok(())
    );
    run(&mut e, 2, &mut out);
    assert_eq!(e.fading(), 3);
    run(&mut e, 10, &mut out);
    assert_eq!(host.read().map(|r| r.faults), Some(0), "a fade was cut");
}

#[test]
fn item9_the_carry_shrinks_once_a_dense_plan_has_settled() {
    let mut s = SongBuilder::new(map(0));
    let t = s.add_as(NodeId(1), tone());
    s.output(t, 0, 0);
    for i in 0..40 {
        s.note(t, note(i, Beat::ZERO, Beat::whole(8), 110.0 + i as f32));
    }
    let dense = s.build().unwrap();
    let sparse = tones(&[1]);
    let (mut host, mut e) = start(&dense);
    let mut out = Vec::new();
    run(&mut e, 2, &mut out);
    assert!(host.carry() >= 40);
    assert_eq!(host.continue_at(&sparse, at(2 * Q as u64)), Ok(()));
    assert!(host.carry() >= 40, "the dense plan is still in force");
    run(&mut e, 4, &mut out);
    assert!(
        host.carry() < 40,
        "carry {} after the dense plan settled",
        host.carry()
    );
    // And what it now sizes for still holds every note through the next swap.
    assert_eq!(host.continue_at(&dense, at(6 * Q as u64)), Ok(()));
    run(&mut e, 4, &mut out);
    assert_eq!(host.continue_at(&sparse, at(10 * Q as u64)), Ok(()));
    run(&mut e, 80, &mut out);
    assert_eq!(host.read().map(|r| r.faults), Some(0));
}

#[test]
fn a_block_rate_port_takes_one_value_a_quantum_and_skipping_does_not_change_it() {
    let mut s = SongBuilder::new(map(0));
    let p = s.add_as(NodeId(1), Probe);
    s.output(p, 0, 0);
    // A ramp from 0 to 640 over 64,000 frames: 0.01 a frame.
    s.bind(
        p,
        Probe::B,
        Curve::new([(Beat::ZERO, 0.0), (frames(64_000), 640.0)]),
    );
    s.bind(p, Probe::V, Curve::constant(0.0));
    let song = s.build().unwrap();
    let out = one(&song, 100);
    for (q, block) in out.chunks(Q).enumerate() {
        let want = Value::of(&[(0, 0.0), (64_000, 640.0)], (q * Q) as i64, 1).at(0);
        assert!(block.iter().all(|&y| y == want), "quantum {q}");
    }
    let (_h, mut e) = start(&song);
    e.skipping(false);
    let mut rendered = Vec::new();
    run(&mut e, 100, &mut rendered);
    assert_eq!(rendered, out);
}

#[test]
fn an_edge_reversed_between_two_kept_nodes_is_cut_not_crossfaded() {
    // Old a -> t, new t -> a: both at once would be a loop with no delay.
    let song = |forward: bool| {
        let mut s = SongBuilder::new(map(0));
        let a = s.add_as(NodeId(1), Thru);
        let t = s.add_as(NodeId(2), Thru);
        let n = s.add_as(NodeId(3), Noise);
        if forward {
            s.audio(n, 0, a, 0);
            s.audio(a, 0, t, 0);
            s.output(t, 0, 0);
        } else {
            s.audio(n, 0, t, 0);
            s.audio(t, 0, a, 0);
            s.output(a, 0, 0);
        }
        s.build().unwrap()
    };
    let (mut host, mut e) = start(&song(true));
    let mut out = Vec::new();
    run(&mut e, 10, &mut out);
    assert_eq!(host.continue_at(&song(false), at(10 * Q as u64)), Ok(()));
    run(&mut e, 1, &mut out);
    // Three edges stop: n -> a and t -> output fade; a -> t (reversed) is cut.
    assert_eq!(e.fades(), 2, "the reversed edge was cut at the landing");
    run(&mut e, 19, &mut out);
    assert!(out.iter().all(|x| x.is_finite()) && peak(&out[10 * Q..]) > 0.1);
    assert_eq!(e.fades(), 0);
    assert_eq!(host.read().map(|r| r.faults), Some(0));
}

// Slice 1b review round 1: each test failed at 19288ed18.

/// A constant `v` on its audio output (`tag` only tells two recipes apart).
#[derive(Debug, Clone, PartialEq)]
struct Level {
    v: f32,
    tag: u32,
}
kind!(Level {
    hit: NoNotes,
    ports: {},
    shape: |_| Shape {
        audio_out: 1,
        ..Shape::default()
    },
    make: |l, _| LevelNode(l.v),
    playable: |_| true,
});
struct LevelNode(f32);
impl Node for LevelNode {
    fn reset(&mut self) {}
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let v = self.0;
        cx.output(0).fill(v);
        Activity::Advance
    }
}

/// Writes `x` to a modulation output whose declared range is `-3e38..=3e38`.
#[derive(Debug, Clone, PartialEq)]
struct Wide {
    x: f32,
}
kind!(Wide {
    hit: NoNotes,
    ports: {},
    mods: { WIDE: (-3e38, 3e38) },
    shape: |_| Shape { audio_out: 1, ..Shape::default() },
    make: |w, _| WideNode(w.x),
    playable: |_| true,
});
struct WideNode(f32);
impl Node for WideNode {
    fn reset(&mut self) {}
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let x = self.0;
        cx.mod_out(Wide::WIDE).fill(x);
        Activity::Advance
    }
}

#[test]
fn r1_a1_a_missed_readout_after_a_settled_plan_cuts_no_fade() {
    let (mut host, mut e) = start(&tones(&[1, 2, 3, 4]));
    let mut out = Vec::new();
    run(&mut e, 1, &mut out);
    assert_eq!(host.continue_at(&tones(&[1]), at(Q as u64)), Ok(()));
    run(&mut e, 1, &mut out);
    assert_eq!(host.continue_at(&tones(&[1]), at(2 * Q as u64)), Ok(()));
    run(&mut e, 1, &mut out);
    assert_eq!(host.continue_at(&tones(&[1]), at(3 * Q as u64)), Ok(()));
    // The next publish finds the page being written.
    host.miss_reads(true);
    assert_eq!(host.continue_at(&tones(&[1]), at(4 * Q as u64)), Ok(()));
    host.miss_reads(false);
    run(&mut e, 1, &mut out);
    assert_eq!(e.fading(), 3, "the fades run on past the landing");
    run(&mut e, 1, &mut out);
    assert_eq!(host.read().map(|r| r.faults), Some(0), "a fade was cut");
}

#[test]
fn r1_a2_held_occurrences_that_outlive_their_loop_keep_their_rows() {
    let (t, log) = trace();
    let looped = trace_song(&t, &[(1, Beat::ZERO, frames(4_096))], |s, _| {
        s.looped(Beat::ZERO, frames(128), Turn::Hold)
    });
    let unlooped = trace_song(&t, &[(1, Beat::ZERO, frames(4_096))], |_, _| {});
    let (mut host, mut e) = Host::new(&Config {
        injected: 0,
        ..Config::default()
    })
    .unwrap();
    assert_eq!(host.seek_at(&looped, at(0), SongFrame(0)), Ok(()));
    let mut out = Vec::new();
    run(&mut e, 16, &mut out);
    assert_eq!(host.continue_at(&unlooped, at(1_024)), Ok(()));
    run(&mut e, 4, &mut out);
    assert_eq!(host.continue_at(&unlooped, at(1_536)), Ok(()));
    run(&mut e, 120, &mut out);
    assert_eq!(host.read().map(|r| r.faults & fault::TABLE_FULL), Some(0));
    assert!(
        stuck(&log.lock().unwrap()).is_empty(),
        "an occurrence lost its Off"
    );
}

/// Sources 1 (silent) and 5 (a sine) into a sink 3; `edge` says whether 5 feeds it.
fn fan(edge: bool) -> Song {
    let mut s = SongBuilder::new(map(0));
    let quiet = s.add_as(NodeId(1), Level { v: 0.0, tag: 0 });
    let sink = s.add_as(NodeId(3), Thru);
    let src = s.add_as(NodeId(5), Sine { hz: 220.0 });
    s.audio(quiet, 0, sink, 0);
    if edge {
        s.audio(src, 0, sink, 0);
    }
    s.output(sink, 0, 0);
    s.build().unwrap()
}

#[test]
fn r1_a3_a_no_op_landing_keeps_a_fade_in_flight() {
    let play = |again: bool| {
        let (mut host, mut e) = start(&fan(true));
        let mut out = Vec::new();
        run(&mut e, 10, &mut out);
        assert_eq!(host.continue_at(&fan(false), at(10 * Q as u64)), Ok(()));
        if again {
            assert_eq!(host.continue_at(&fan(false), at(11 * Q as u64)), Ok(()));
        }
        run(&mut e, 20, &mut out);
        out
    };
    assert_eq!(play(true), play(false));
}

#[test]
fn r1_a4_a_fade_interrupted_continues_from_its_gain_and_a_replaced_source_does_not_double() {
    // A kept source's new edge, removed 64 frames into its fade-in.
    let song = |edge: bool| {
        let mut s = SongBuilder::new(map(0));
        let dc = s.add_as(NodeId(1), Level { v: 1.0, tag: 0 });
        let sink = s.add_as(NodeId(2), Thru);
        let quiet = s.add_as(NodeId(3), Level { v: 0.0, tag: 0 });
        s.audio(quiet, 0, sink, 0);
        if edge {
            s.audio(dc, 0, sink, 0);
        }
        s.output(sink, 0, 0);
        s.build().unwrap()
    };
    let (mut host, mut e) = start(&song(false));
    let mut out = Vec::new();
    run(&mut e, 10, &mut out);
    assert_eq!(host.continue_at(&song(true), at(10 * Q as u64)), Ok(()));
    assert_eq!(host.continue_at(&song(false), at(11 * Q as u64)), Ok(()));
    run(&mut e, 10, &mut out);
    let land = 11 * Q;
    assert_eq!(
        out[land], 0.25,
        "the fade-out starts from the gain the fade-in reached"
    );
    // A sounding source replaced by another recipe of the same level.
    let song = |tag: u32| {
        let mut s = SongBuilder::new(map(0));
        let dc = s.add_as(NodeId(1), Level { v: 1.0, tag });
        s.output(dc, 0, 0);
        s.build().unwrap()
    };
    let (mut host, mut e) = start(&song(0));
    let mut out = Vec::new();
    run(&mut e, 10, &mut out);
    assert_eq!(host.continue_at(&song(1), at(10 * Q as u64)), Ok(()));
    run(&mut e, 10, &mut out);
    assert!(
        out.iter().all(|&y| (y - 1.0).abs() < 1e-6),
        "the replacement doubled the level"
    );
}

#[test]
fn r1_a5_a_changed_modulation_driver_crossfades() {
    let song = |high: bool| {
        let mut s = SongBuilder::new(map(0));
        let p = s.add_as(NodeId(1), Probe);
        let lo = s.add_as(NodeId(2), Level { v: -1.0, tag: 0 });
        let hi = s.add_as(NodeId(3), Level { v: 1.0, tag: 0 });
        s.output(p, 0, 0);
        s.bind(p, Probe::B, Curve::constant(0.0));
        let from = if high { hi } else { lo };
        s.modulate(from, Tap::Audio(0), p, Probe::V, Map::onto(0.0, 1.0));
        s.build().unwrap()
    };
    let (mut host, mut e) = start(&song(false));
    let mut out = Vec::new();
    run(&mut e, 10, &mut out);
    let land = 10 * Q + 7;
    assert_eq!(host.continue_at(&song(true), at(land as u64)), Ok(()));
    run(&mut e, 10, &mut out);
    for i in 0..FADE as usize {
        let g = i as f32 / FADE as f32;
        assert!(
            (out[land + i] - g).abs() < 1e-5,
            "frame {i}: {}",
            out[land + i]
        );
    }
}

#[test]
fn r1_b4_a_mapping_over_a_wide_range_reaches_its_ends() {
    for (x, want) in [(3e38f32, 1.0f32), (0.0, 0.5), (-3e38, 0.0)] {
        let mut s = SongBuilder::new(map(0));
        let p = s.add_as(NodeId(1), Probe);
        let w = s.add_as(NodeId(2), Wide { x });
        s.output(p, 0, 0);
        s.bind(p, Probe::B, Curve::constant(0.0));
        s.modulate(w, Wide::WIDE, p, Probe::V, Map::onto(0.0, 1.0));
        let out = one(&s.build().unwrap(), 2);
        assert_eq!(out[10], want, "x = {x}");
    }
}

#[test]
fn r1_b5_a_delayed_modulation_edge_starts_at_the_port_default() {
    // The source's range is 0..1 mapped onto 0..1; its path is aligned by 7
    // frames behind a latent sibling. Before its first sample arrives the
    // port must read its default, not the mapped 0.
    let mut s = SongBuilder::new(map(0));
    let src = s.add_as(NodeId(1), Level { v: 1.0, tag: 0 });
    let late = s.add_as(NodeId(2), Late { frames: 7 });
    let p = s.add_as(NodeId(3), Gauge);
    s.audio(src, 0, late, 0);
    s.audio(late, 0, p, 0);
    s.modulate(src, Tap::Audio(0), p, Gauge::G, Map::onto(-1.0, 1.0));
    s.output(p, 0, 0);
    let out = one(&s.build().unwrap(), 1);
    assert!(out[..7].iter().all(|&y| y == 0.5), "{:?}", &out[..8]);
    assert_eq!(out[7], 1.0);
}

/// Writes its port `G` (default 0.5, range -1..1) to its output, and takes an input.
#[derive(Debug, Clone, PartialEq)]
struct Gauge;
kind!(Gauge {
    hit: NoNotes,
    ports: { G: Ratio = Audio(-1.0, 1.0, 0.5) },
    shape: |_| Shape { audio_in: 1, audio_out: 1, ..Shape::default() },
    make: |_, _| GaugeNode,
    playable: |_| true,
});
struct GaugeNode;
impl Node for GaugeNode {
    fn reset(&mut self) {}
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let g = cx.value(Gauge::G);
        for (i, o) in cx.output(0).iter_mut().enumerate() {
            *o = g.at(i);
        }
        Activity::Advance
    }
}

#[test]
fn r1_c1_an_injected_note_sends_its_onset() {
    let (t, _) = trace();
    let (ducker, log) = trace();
    let song = drums(&t, &ducker, &[], &[], |_| {});
    let kit: NodeRef<Trace> = SongBuilder::new(map(0)).add_as(NodeId(1), t.clone());
    let (mut host, mut e) = start(&song);
    let mut out = Vec::new();
    run(&mut e, 3, &mut out);
    assert!(host.inject(kit, Ev::on(Hit(110.0), 0.5)).is_ok());
    assert!(host.inject(kit, Ev::on(Hit(220.0), 0.5)).is_ok());
    run(&mut e, 2, &mut out);
    assert_eq!(
        onset_frames(&log),
        [3 * Q as u64],
        "only the kick's onset, on its frame"
    );
}

#[test]
fn r1_d1_a_fade_a_full_table_cannot_take_goes_back_to_the_host() {
    // The direct edge 1 -> 3 is aligned by 7 frames (behind 1 -> 2 -> 3):
    // its state owns a ring, which must not be freed on the audio thread.
    let song = |direct: bool| {
        let mut s = SongBuilder::new(map(0));
        let src = s.add_as(NodeId(1), Level { v: 1.0, tag: 0 });
        let late = s.add_as(NodeId(2), Late { frames: 7 });
        let sink = s.add_as(NodeId(3), Thru);
        s.audio(src, 0, late, 0);
        s.audio(late, 0, sink, 0);
        if direct {
            s.audio(src, 0, sink, 0);
        }
        s.output(sink, 0, 0);
        s.build().unwrap()
    };
    let (mut host, mut e) = start(&song(true));
    let mut out = Vec::new();
    run(&mut e, 10, &mut out);
    host.squeeze_fades(true);
    assert_eq!(host.continue_at(&song(false), at(10 * Q as u64)), Ok(()));
    run(&mut e, 2, &mut out);
    let faults = host.read().map_or(0, |r| r.faults);
    assert_ne!(faults & fault::TABLE_FULL, 0, "the squeezed table was full");
    assert_eq!(
        host.drain(),
        2,
        "the old plan and the edge's state came back"
    );
}

#[test]
fn r1_a5_b_a_changed_bound_source_crossfades_per_sample_and_per_quantum() {
    let song = |v: f32| {
        let mut s = SongBuilder::new(map(0));
        let p = s.add_as(NodeId(1), Probe);
        s.output(p, 0, 0);
        s.bind(p, Probe::V, Curve::constant(v));
        s.bind(p, Probe::B, Curve::constant(10.0 * v));
        s.build().unwrap()
    };
    let (mut host, mut e) = start(&song(0.0));
    let mut out = Vec::new();
    run(&mut e, 10, &mut out);
    let land = 10 * Q + 7;
    assert_eq!(host.continue_at(&song(1.0), at(land as u64)), Ok(()));
    run(&mut e, 10, &mut out);
    let g = |f: usize| ((f - land) as f32 / FADE as f32).min(1.0);
    for (f, &y) in out.iter().enumerate().skip(land).take(FADE as usize + Q) {
        // The audio-rate port blends per sample; the block-rate one takes the
        // blend at each quantum's first frame (the landing's quantum latched before it).
        let first = f / Q * Q;
        let b = if first < land { 0.0 } else { 10.0 * g(first) };
        let want = g(f) + b;
        assert!((y - want).abs() < 1e-4, "frame {f}: {} != {want}", y);
    }
}

#[test]
fn r1_c3_an_onset_filter_may_capture_a_threshold() {
    let (t, _) = trace();
    let (ducker, log) = trace();
    let mut s = SongBuilder::new(map(0));
    let kit = s.add_as(NodeId(1), t.clone());
    let duck = s.add_as(NodeId(2), ducker.clone());
    s.output(kit, 0, 0);
    s.output(duck, 0, 0);
    s.note(
        kit,
        Note::new(frames(10), frames(50), Hit(110.0)).id(NoteId(1)),
    );
    s.note(
        kit,
        Note::new(frames(100), frames(50), Hit(220.0)).id(NoteId(2)),
    );
    let below = 150.0f32;
    s.onsets(kit, duck, move |h: &Hit| h.0 < below);
    one(&s.build().unwrap(), 4);
    assert_eq!(onset_frames(&log), [10]);
}

#[test]
fn r1_d3_a_composed_source_drives_a_port_on_each_part_s_clock() {
    let mut s = SongBuilder::new(map(0));
    let p = s.add_as(NodeId(1), Probe);
    s.output(p, 0, 0);
    let ramp = Curve::new([(Beat::ZERO, 0.0), (Beat::whole(1), 1.0)]);
    s.bind(
        p,
        Probe::V,
        Source::from(ramp) + Source::live(0, Map::onto(0.0, 10.0)),
    );
    s.bind(
        p,
        Probe::B,
        Source::from(Curve::constant(2.0)) * Source::from(Curve::constant(0.25)),
    );
    let (host, mut e) = start(&s.build().unwrap());
    host.live(0).unwrap().set(0.5);
    let mut out = Vec::new();
    run(&mut e, 8, &mut out);
    for (f, &y) in out.iter().enumerate() {
        let want = f as f32 / BEAT as f32 + 5.0 + 0.5;
        assert!((y - want).abs() < 1e-4, "frame {f}: {y} != {want}");
    }
}

#[test]
fn r1_a8_an_event_the_host_cannot_send_comes_back() {
    let (mut host, mut e) = Host::new(&Config {
        inject: 1,
        ..Config::default()
    })
    .unwrap();
    let t: NodeRef<Tone> = SongBuilder::new(map(0)).add_as(NodeId(1), tone());
    assert!(host.inject(t, Ev::off(Occurrence(5))).is_ok());
    let back = host.inject(t, Ev::on(Hit(330.0), 0.5)).unwrap_err();
    assert_eq!(back.why, Refusal::Backpressure);
    e.step();
    assert!(host.inject(t, back.ev).is_ok(), "the event came back whole");
}

#[test]
fn r1_f_the_readout_counts_only_fades_still_sounding() {
    let (mut host, mut e) = start(&fan(true));
    let mut out = Vec::new();
    run(&mut e, 10, &mut out);
    assert_eq!(host.continue_at(&fan(false), at(10 * Q as u64)), Ok(()));
    run(&mut e, 1, &mut out);
    assert_eq!(host.read().map(|r| r.fades), Some(1));
    run(&mut e, 10, &mut out);
    assert_eq!(host.read().map(|r| r.fades), Some(0));
}

// Slice 1b review round 1, tests that could not fail (T1-T5).

/// A sine at `hz` on its audio output and one at twice `hz` on its modulation output.
#[derive(Debug, Clone, PartialEq)]
struct Twin {
    hz: f64,
}
kind!(Twin {
    hit: NoNotes,
    ports: {},
    mods: { DOUBLE: (-1.0, 1.0) },
    shape: |_| Shape { audio_out: 1, ..Shape::default() },
    make: |t, p| TwinNode {
        one: SineNode { inc: t.hz / f64::from(p.rate), phase: 0.0 },
        two: SineNode { inc: 2.0 * t.hz / f64::from(p.rate), phase: 0.0 },
    },
    playable: |_| true,
});
struct TwinNode {
    one: SineNode,
    two: SineNode,
}
impl Node for TwinNode {
    fn reset(&mut self) {
        self.one.phase = 0.0;
        self.two.phase = 0.0;
    }
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        for o in cx.output(0).iter_mut() {
            *o = self.one.next();
        }
        for o in cx.mod_out(Twin::DOUBLE).iter_mut() {
            *o = self.two.next();
        }
        Activity::Advance
    }
}

#[test]
fn r1_t1_fm_through_either_tap_equals_the_same_modulation_inside_one_node() {
    for (tap, hz) in [(Tap::Audio(0), 330.0), (Tap::Mod(Twin::DOUBLE), 660.0)] {
        let mut s = SongBuilder::new(map(0));
        let m = s.add_as(NodeId(1), Twin { hz: 330.0 });
        let c = s.add_as(NodeId(2), Carrier);
        s.modulate(m, tap, c, Carrier::FREQ, Map::onto(300.0, 500.0));
        s.output(c, 0, 0);
        let graph = one(&s.build().unwrap(), 400);
        let mut s = SongBuilder::new(map(0));
        let r = s.add_as(
            NodeId(1),
            FmRef {
                hz,
                lo: 300.0,
                hi: 500.0,
            },
        );
        s.output(r, 0, 0);
        let inside = one(&s.build().unwrap(), 400);
        assert_eq!(graph, inside, "through the tap carrying {hz} Hz");
        assert!(peak(&graph) > 0.5);
    }
}

#[test]
fn r1_t1_a_block_rate_port_driven_by_an_edge_takes_the_mapped_value_at_each_quantum_start() {
    let mut s = SongBuilder::new(map(0));
    let m = s.add_as(NodeId(1), Twin { hz: 50.0 });
    let p = s.add_as(NodeId(2), Probe);
    s.modulate(m, Twin::DOUBLE, p, Probe::B, Map::onto(-10.0, 10.0));
    s.bind(p, Probe::V, Curve::constant(0.0));
    s.output(p, 0, 0);
    let out = one(&s.build().unwrap(), 100);
    let mut sine = SineNode {
        inc: 100.0 / f64::from(RATE),
        phase: 0.0,
    };
    let mut changes = 0;
    for (q, block) in out.chunks(Q).enumerate() {
        let x = f64::from(sine.next());
        for _ in 1..Q {
            sine.next();
        }
        let want = (-10.0 + (x + 1.0) * (20.0 / 2.0)) as f32;
        assert!(
            block.iter().all(|&y| y == want),
            "quantum {q}: {} != {want}",
            block[0]
        );
        changes += usize::from(q > 0 && out[q * Q] != out[q * Q - 1]);
    }
    assert!(changes > 90, "the driver moves every quantum");
}

/// A node that plays (0.5 times) its input, pulsed to 1 on each onset, and
/// logs each onset with its frame.
#[derive(Clone)]
struct Ear {
    log: Arc<Mutex<Vec<Seen>>>,
}
impl std::fmt::Debug for Ear {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Ear")
    }
}
impl PartialEq for Ear {
    fn eq(&self, o: &Ear) -> bool {
        Arc::ptr_eq(&self.log, &o.log)
    }
}
kind!(Ear {
    hit: NoNotes,
    ports: {},
    shape: |_| Shape {
        audio_in: 1,
        audio_out: 1,
        ..Shape::default()
    },
    make: |e, _| EarNode { log: e.log.clone() },
    playable: |_| true,
});
struct EarNode {
    log: Arc<Mutex<Vec<Seen>>>,
}
impl Node for EarNode {
    fn reset(&mut self) {}
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let input = cx.input(0);
        for (o, &x) in cx.output(0).iter_mut().zip(input) {
            *o = 0.5 * x;
        }
        for ev in cx.events() {
            if let What::Onset { .. } = ev.what {
                let at = ev.at as usize;
                if let Some(o) = cx.output(0).get_mut(at) {
                    *o = 1.0;
                }
                let frame = cx.now().0 + at as u64;
                self.log.lock().unwrap().push(Seen::Onset(ev.occ, frame));
            }
        }
        Activity::Advance
    }
}

#[test]
fn r1_t5_an_onset_at_a_landing_on_a_loop_turn_inside_a_feedback_group_is_the_same_at_any_stride() {
    let song = |t: &Trace, ear: &Ear, notes: &[i64]| {
        let mut s = SongBuilder::new(map(0));
        let kit = s.add_as(NodeId(1), t.clone());
        let e = s.add_as(NodeId(2), ear.clone());
        let g = s.add_as(NodeId(3), Thru);
        let d = s.add_as(NodeId(4), Delay { frames: 16 });
        s.audio(e, 0, g, 0);
        s.audio(g, 0, d, 0);
        s.audio(d, 0, e, 0);
        s.bind(g, Thru::GAIN, Curve::constant(0.7));
        s.output(e, 0, 0);
        s.output(kit, 0, 0);
        for &k in notes {
            s.note(
                kit,
                Note::new(frames(k), frames(30), Hit(110.0)).id(NoteId(k as u32)),
            );
        }
        s.onsets(kit, e, |_| true);
        s.looped(Beat::ZERO, frames(343), Turn::Restrike);
        s.build().unwrap()
    };
    let play = |stride: usize| {
        let (t, _) = trace();
        let log = Arc::new(Mutex::new(Vec::with_capacity(10_000)));
        let ear = Ear { log: log.clone() };
        let (mut host, mut e) = start(&song(&t, &ear, &[0, 100]));
        e.feedback_stride(stride);
        let mut out = Vec::new();
        run(&mut e, 5, &mut out);
        // The landing is on the loop's first turn, 23 frames into a quantum.
        assert_eq!(
            host.continue_at(&song(&t, &ear, &[0, 100, 200]), at(343)),
            Ok(())
        );
        run(&mut e, 15, &mut out);
        let seen = log.lock().unwrap().clone();
        (out, seen)
    };
    let (out, seen) = play(16);
    assert!(
        seen.iter().any(|s| matches!(s, Seen::Onset(_, 343))),
        "an onset on the turn: {seen:?}"
    );
    assert!(peak(&out[343 + 16..]) > 0.3, "the onset feeds back");
    assert_eq!(play(1), (out, seen));
}

/// Plays its block-rate port `SB` while a note sounds; dormant otherwise.
#[derive(Debug, Clone, PartialEq)]
struct Sleeper;
kind!(Sleeper {
    hit: Hit,
    ports: { SB: Ratio = Block(-1000.0, 1000.0, 0.0) },
    shape: |_| Shape { audio_out: 1, ..Shape::default() },
    make: |_, _| SleeperNode { on: 0 },
    playable: |_| true,
});
struct SleeperNode {
    on: u32,
}
impl Node for SleeperNode {
    fn reset(&mut self) {
        self.on = 0;
    }
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let b = cx.value(Sleeper::SB).at(0);
        let mut from = 0;
        for ev in cx.events() {
            let at = ev.at as usize;
            let v = if self.on > 0 { b } else { 0.0 };
            cx.output(0)[from..at].fill(v);
            from = at;
            match ev.what {
                What::On { .. } => self.on += 1,
                What::Off => self.on = self.on.saturating_sub(1),
                What::Onset { .. } => {}
            }
        }
        let v = if self.on > 0 { b } else { 0.0 };
        let n = cx.frames();
        cx.output(0)[from..n].fill(v);
        if self.on == 0 {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}

#[test]
fn r1_t3_a_node_asleep_at_a_quantum_s_start_takes_that_start_s_block_value() {
    let wake = 10 * Q + 30;
    let mut s = SongBuilder::new(map(0));
    let n = s.add_as(NodeId(1), Sleeper);
    s.output(n, 0, 0);
    s.bind(
        n,
        Sleeper::SB,
        Curve::new([(Beat::ZERO, 0.0), (frames(64_000), 640.0)]),
    );
    s.note(
        n,
        Note::new(frames(wake as i64), frames(100), Hit(1.0)).id(NoteId(1)),
    );
    let song = s.build().unwrap();
    let play = |skip: bool| {
        let (mut host, mut e) = start(&song);
        e.skipping(skip);
        let mut out = Vec::new();
        run(&mut e, 10, &mut out);
        // A no-op landing on the note's start splits the quantum there: the
        // node sleeps through the first slice and wakes in the second.
        assert_eq!(host.continue_at(&song, at(wake as u64)), Ok(()));
        run(&mut e, 5, &mut out);
        out
    };
    let out = play(true);
    let want = Value::of(&[(0, 0.0), (64_000, 640.0)], (10 * Q) as i64, 1).at(0);
    assert!(want > 0.0);
    assert!(
        out[wake..wake + 34].iter().all(|&y| y == want),
        "{}",
        out[wake]
    );
    assert_eq!(out, play(false));
}

#[test]
fn r1_t2_an_impulse_through_a_loop_with_two_delays_follows_its_recurrence() {
    // a = pulse + 0.5 a[t - 4] + 0.4 a[t - 16], one strongly connected group.
    let mut s = SongBuilder::new(map(0));
    let p = s.add_as(NodeId(1), Pulse { at: 0 });
    let a = s.add_as(NodeId(2), Thru);
    let g4 = s.add_as(NodeId(3), Thru);
    let d4 = s.add_as(NodeId(4), Delay { frames: 4 });
    let g16 = s.add_as(NodeId(5), Thru);
    let d16 = s.add_as(NodeId(6), Delay { frames: 16 });
    s.audio(p, 0, a, 0);
    s.audio(d4, 0, a, 0);
    s.audio(d16, 0, a, 0);
    s.audio(a, 0, g4, 0);
    s.audio(g4, 0, d4, 0);
    s.audio(a, 0, g16, 0);
    s.audio(g16, 0, d16, 0);
    s.bind(g4, Thru::GAIN, Curve::constant(0.5));
    s.bind(g16, Thru::GAIN, Curve::constant(0.4));
    s.output(a, 0, 0);
    let song = s.build().unwrap();
    let group = song.graph().groups.iter().find(|g| g.delays.len() == 2);
    assert_eq!(
        group.map(|g| g.stride),
        Some(4),
        "one group, sliced by its shorter delay"
    );
    let n = 40 * Q;
    let mut want = vec![0.0f64; n];
    for t in 0..n {
        let back = |d: usize| if t >= d { want[t - d] } else { 0.0 };
        want[t] = if t == 0 { 1.0 } else { 0.0 } + 0.5 * back(4) + 0.4 * back(16);
    }
    let got = one(&song, 40);
    for (t, (&y, &w)) in got.iter().zip(&want).enumerate() {
        assert!(
            (f64::from(y) - w).abs() <= 1e-5 * w.abs().max(1.0),
            "frame {t}: {y} != {w}"
        );
    }
    assert!(peak(&got[100..]) > 0.05);
    let (_h, mut e) = start(&song);
    e.feedback_stride(1);
    let mut single = Vec::new();
    run(&mut e, 40, &mut single);
    assert_eq!(single, got, "one frame at a time");
}

// Slice 1b review round 2: each test failed at f380e6cf7.

/// Its input plus a constant `v`.
#[derive(Debug, Clone, PartialEq)]
struct Plus {
    v: f32,
}
kind!(Plus {
    hit: NoNotes,
    ports: {},
    shape: |_| Shape {
        audio_in: 1,
        audio_out: 1,
        ..Shape::default()
    },
    make: |p, _| PlusNode(p.v),
    playable: |_| true,
});
struct PlusNode(f32);
impl Node for PlusNode {
    fn reset(&mut self) {}
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let v = self.0;
        let input = cx.input(0);
        for (o, &x) in cx.output(0).iter_mut().zip(input) {
            *o = x + v;
        }
        Activity::Advance
    }
}

/// A thru 1 to the output and a constant-plus-input 2, with the edges named.
fn pair_edges(one_to_two: bool, two_to_one: bool) -> Song {
    let mut s = SongBuilder::new(map(0));
    let a = s.add_as(NodeId(1), Thru);
    let b = s.add_as(NodeId(2), Plus { v: 1.0 });
    if one_to_two {
        s.audio(a, 0, b, 0);
    }
    if two_to_one {
        s.audio(b, 0, a, 0);
    }
    s.output(a, 0, 0);
    s.build().unwrap()
}

#[test]
fn r2_g1_a_fade_that_ended_long_ago_cannot_cut_a_live_one() {
    // grok: 1 -> 2, then 2 -> 1 (1 -> 2 fades), 8 quanta later neither.
    let (mut host, mut e) = start(&pair_edges(true, false));
    let mut out = Vec::new();
    run(&mut e, 1, &mut out);
    assert_eq!(
        host.continue_at(&pair_edges(false, true), at(Q as u64)),
        Ok(())
    );
    run(&mut e, 8, &mut out);
    assert_eq!(
        host.continue_at(&pair_edges(false, false), at(9 * Q as u64)),
        Ok(())
    );
    run(&mut e, 1, &mut out);
    assert_eq!(e.fades(), 1, "the 2 -> 1 fade sounds");
    assert!(
        out[9 * Q] > 0.9,
        "the fade starts at full gain: {}",
        out[9 * Q]
    );
}

#[test]
fn r2_g1_an_edge_a_plan_cuts_is_no_want_for_the_next() {
    // muse: A -> B, reversed to B -> A (A -> B is cut), then within FADE B -> A removed.
    let (mut host, mut e) = start(&pair_edges(true, false));
    let mut out = Vec::new();
    run(&mut e, 2, &mut out);
    assert_eq!(
        host.continue_at(&pair_edges(false, true), at(2 * Q as u64)),
        Ok(())
    );
    run(&mut e, 1, &mut out);
    assert_eq!(
        host.continue_at(&pair_edges(false, false), at(3 * Q as u64)),
        Ok(())
    );
    run(&mut e, 1, &mut out);
    assert_eq!(e.fades(), 1, "the live 2 -> 1 fade is kept");
}

#[test]
fn r2_g1_audio_does_not_depend_on_when_the_host_reads_a_page() {
    // sol: 3 -> 5 removed at 64, 5 -> 3 installed at 128 and removed at 384.
    let song = |three_five: bool, five_three: bool| {
        let mut s = SongBuilder::new(map(0));
        let s1 = s.add_as(NodeId(1), Sine { hz: 220.0 });
        let s2 = s.add_as(NodeId(2), Sine { hz: 330.0 });
        let three = s.add_as(NodeId(3), Thru);
        let five = s.add_as(NodeId(5), Thru);
        s.audio(s1, 0, three, 0);
        s.audio(s2, 0, five, 0);
        if three_five {
            s.audio(three, 0, five, 0);
        }
        if five_three {
            s.audio(five, 0, three, 0);
        }
        s.output(three, 0, 0);
        s.output(five, 0, 1);
        s.build().unwrap()
    };
    let play = |see_late: bool| {
        let (mut host, mut e) = start(&song(true, false));
        let mut left = Vec::new();
        let mut right = Vec::new();
        let mut step = |e: &mut Engine, n: usize| {
            for _ in 0..n {
                let block = assert_no_alloc(|| {
                    let b = e.step();
                    (b[0], b[1])
                });
                left.extend_from_slice(&block.0);
                right.extend_from_slice(&block.1);
            }
        };
        step(&mut e, 1);
        assert_eq!(host.continue_at(&song(false, false), at(64)), Ok(()));
        step(&mut e, 1);
        host.miss_reads(see_late);
        assert_eq!(host.continue_at(&song(false, true), at(128)), Ok(()));
        step(&mut e, 4);
        host.miss_reads(false);
        assert_eq!(host.continue_at(&song(false, false), at(384)), Ok(()));
        step(&mut e, 10);
        (left, right)
    };
    let early = play(false);
    assert!(peak(&early.0[384..640]) > 0.1);
    assert_eq!(
        early,
        play(true),
        "the first look at the page moved the audio"
    );
}

#[test]
fn r2_g2_a_cancelled_injected_strike_sends_no_onset() {
    let (t, _) = trace();
    let (ducker, log) = trace();
    let song = drums(&t, &ducker, &[], &[], |_| {});
    let kit: NodeRef<Trace> = SongBuilder::new(map(0)).add_as(NodeId(1), t.clone());
    let (mut host, mut e) = start(&song);
    let mut out = Vec::new();
    run(&mut e, 2, &mut out);
    let occ = host.inject(kit, Ev::on(Hit(110.0), 1.0)).unwrap();
    assert!(host.inject(kit, Ev::off(occ)).is_ok());
    run(&mut e, 2, &mut out);
    assert_eq!(
        onset_frames(&log),
        [0u64; 0],
        "an onset for a note that never sounded"
    );
}

#[test]
fn r2_g4_cohorts_queued_ahead_add_up() {
    // neon: Hold loop with 20 notes, then the loop removed with 180 more, then empty, all queued.
    let tone_song = |looped: bool, more: bool, any: bool| {
        let mut s = SongBuilder::new(map(0));
        let t = s.add_as(NodeId(1), tone());
        s.output(t, 0, 0);
        if any {
            for i in 1..=20u32 {
                s.note(
                    t,
                    Note::new(frames(20_000), frames(640), Hit(220.0)).id(NoteId(i)),
                );
            }
        }
        if more {
            for i in 1..=180i64 {
                let n = Note::new(
                    frames(20_000 - 64 * i),
                    frames(10_000 + 128 * i),
                    Hit(330.0),
                )
                .id(NoteId(20 + i as u32));
                s.note(t, n);
            }
        }
        if looped {
            s.looped(frames(20_000), frames(20_064), Turn::Hold);
        }
        s.build().unwrap()
    };
    let (mut host, mut e) = Host::new(&Config::default()).unwrap();
    assert_eq!(
        host.seek_at(&tone_song(false, false, false), at(0), SongFrame(19_936)),
        Ok(())
    );
    let mut out = Vec::new();
    run(&mut e, 1, &mut out);
    assert_eq!(
        host.continue_at(&tone_song(true, false, true), at(64)),
        Ok(())
    );
    assert_eq!(
        host.continue_at(&tone_song(false, true, true), at(640)),
        Ok(())
    );
    assert_eq!(
        host.continue_at(&tone_song(false, false, false), at(704)),
        Ok(())
    );
    run(&mut e, 40, &mut out);
    assert_eq!(host.read().map(|r| r.faults & fault::TABLE_FULL), Some(0));
    assert!(e.sounding().is_empty(), "notes left without their Off");
}

#[test]
fn r2_g5_a_replacing_source_under_a_new_name_enters_from_silence() {
    let song = |id: u32| {
        let mut s = SongBuilder::new(map(0));
        let dc = s.add_as(NodeId(id), Level { v: 1.0, tag: 0 });
        let thru = s.add_as(NodeId(3), Thru);
        s.audio(dc, 0, thru, 0);
        s.output(thru, 0, 0);
        s.build().unwrap()
    };
    let (mut host, mut e) = start(&song(1));
    let mut out = Vec::new();
    run(&mut e, 10, &mut out);
    assert_eq!(host.continue_at(&song(2), at(10 * Q as u64)), Ok(()));
    run(&mut e, 10, &mut out);
    assert!(
        out.iter().all(|&y| (y - 1.0).abs() < 1e-5),
        "peak {}",
        peak(&out)
    );
}

#[test]
fn r2_g6_an_injected_note_through_a_filter_that_allocates_keeps_step_allocation_free() {
    let (t, _) = trace();
    let (ducker, log) = trace();
    let mut s = SongBuilder::new(map(0));
    let kit = s.add_as(NodeId(1), t.clone());
    let duck = s.add_as(NodeId(2), ducker.clone());
    s.output(kit, 0, 0);
    s.output(duck, 0, 0);
    let below = 150.0f32;
    s.onsets(kit, duck, move |h: &Hit| {
        let scratch: Vec<f32> = std::iter::repeat_n(h.0, 4).collect();
        scratch.iter().all(|&x| x < below)
    });
    let (mut host, mut e) = start(&s.build().unwrap());
    let mut out = Vec::new();
    run(&mut e, 3, &mut out);
    assert!(host.inject(kit, Ev::on(Hit(110.0), 0.5)).is_ok());
    assert!(host.inject(kit, Ev::on(Hit(220.0), 0.5)).is_ok());
    // `run` fails on any allocation or free inside `step`.
    run(&mut e, 2, &mut out);
    assert_eq!(onset_frames(&log), [3 * Q as u64]);
}

#[test]
fn r2_g6_an_injected_note_reads_the_filters_of_the_graph_in_force_when_it_lands() {
    // The kick's edge is in the queued plan, not the one in force when it is injected.
    let (t, _) = trace();
    let (ducker, log) = trace();
    let plain = drums(&t, &ducker, &[], &[], |_| {});
    let mut s = SongBuilder::new(map(0));
    let kit = s.add_as(NodeId(1), t.clone());
    let duck = s.add_as(NodeId(2), ducker.clone());
    s.output(kit, 0, 0);
    s.output(duck, 0, 0);
    s.onsets(kit, duck, |h: &Hit| h.0 > 150.0);
    let snares = s.build().unwrap();
    let (mut host, mut e) = start(&plain);
    let mut out = Vec::new();
    run(&mut e, 3, &mut out);
    assert_eq!(host.continue_at(&snares, at(3 * Q as u64)), Ok(()));
    assert!(host.inject(kit, Ev::on(Hit(110.0), 0.5)).is_ok());
    assert!(host.inject(kit, Ev::on(Hit(220.0), 0.5)).is_ok());
    run(&mut e, 2, &mut out);
    assert_eq!(
        onset_frames(&log).len(),
        1,
        "only the snare passes the graph in force"
    );
    // And with the snares' plan queued for later: the plain graph is in
    // force when the strikes land, so only the kick passes.
    let (t, _) = trace();
    let (ducker, log) = trace();
    let plain = drums(&t, &ducker, &[], &[], |_| {});
    let mut s = SongBuilder::new(map(0));
    let kit = s.add_as(NodeId(1), t.clone());
    let duck = s.add_as(NodeId(2), ducker.clone());
    s.output(kit, 0, 0);
    s.output(duck, 0, 0);
    s.onsets(kit, duck, |h: &Hit| h.0 > 150.0);
    let snares = s.build().unwrap();
    let (mut host, mut e) = start(&plain);
    let mut out = Vec::new();
    run(&mut e, 3, &mut out);
    assert_eq!(host.continue_at(&snares, at(10 * Q as u64)), Ok(()));
    assert!(host.inject(kit, Ev::on(Hit(110.0), 0.5)).is_ok());
    assert!(host.inject(kit, Ev::on(Hit(220.0), 0.5)).is_ok());
    run(&mut e, 2, &mut out);
    assert_eq!(
        onset_frames(&log),
        [3 * Q as u64],
        "only the kick passes the graph in force"
    );
}

#[test]
fn r2_small_one_onset_edge_of_several_can_be_removed() {
    let (t, _) = trace();
    let (ducker, log) = trace();
    let mut s = SongBuilder::new(map(0));
    let kit = s.add_as(NodeId(1), t.clone());
    let duck = s.add_as(NodeId(2), ducker.clone());
    s.output(kit, 0, 0);
    s.output(duck, 0, 0);
    s.note(
        kit,
        Note::new(frames(10), frames(50), Hit(110.0)).id(NoteId(1)),
    );
    s.note(
        kit,
        Note::new(frames(100), frames(50), Hit(220.0)).id(NoteId(2)),
    );
    let _kicks = s.onsets(kit, duck, |h: &Hit| h.0 < 150.0);
    let snares = s.onsets(kit, duck, |h: &Hit| h.0 > 150.0);
    let song = s.build().unwrap();
    let mut e2 = song.edit();
    e2.remove_onset(snares);
    one(&e2.build().unwrap(), 4);
    assert_eq!(onset_frames(&log), [10]);
}

#[test]
fn r2_g1_the_ledger_wants_only_uncut_fades_inside_their_window() {
    // sol's sequence: 3 -> 5 removed at 64 wants its order until 64 + FADE,
    // and no longer once a plan at 128 orders 5 before 3.
    let song = |three_five: bool, five_three: bool| {
        let mut s = SongBuilder::new(map(0));
        let three = s.add_as(NodeId(3), Thru);
        let five = s.add_as(NodeId(5), Thru);
        if three_five {
            s.audio(three, 0, five, 0);
        }
        if five_three {
            s.audio(five, 0, three, 0);
        }
        s.output(three, 0, 0);
        s.output(five, 0, 1);
        s.build().unwrap()
    };
    let edge = (NodeId(3), NodeId(5));
    let (mut host, mut e) = start(&song(true, false));
    let mut out = Vec::new();
    run(&mut e, 1, &mut out);
    assert_eq!(host.continue_at(&song(false, false), at(64)), Ok(()));
    assert_eq!(host.wanted(100), [edge], "in flight inside its window");
    assert_eq!(
        host.wanted(64 + FADE as u64),
        [],
        "over at the end of its window"
    );
    run(&mut e, 1, &mut out);
    assert_eq!(host.continue_at(&song(false, true), at(128)), Ok(()));
    assert_eq!(
        host.wanted(130),
        [],
        "a plan whose order cuts it ends its want"
    );
    // grok's: an edge its own plan cuts (reversed) never wants anything.
    let (mut host, mut e) = start(&pair_edges(true, false));
    run(&mut e, 1, &mut out);
    assert_eq!(
        host.continue_at(&pair_edges(false, true), at(Q as u64)),
        Ok(())
    );
    assert_eq!(host.wanted(Q as u64 + 1), []);
}

#[test]
fn r2_g1_this_landing_s_fades_outrank_older_wants() {
    // Two nodes with no edge: this landing wants 2 before 1, an older one 1 before 2.
    let mut s = SongBuilder::new(map(0));
    let a = s.add_as(NodeId(1), Thru);
    let b = s.add_as(NodeId(2), Thru);
    s.output(a, 0, 0);
    s.output(b, 0, 0);
    let song = s.build().unwrap();
    let now = [(NodeId(2), NodeId(1))];
    let old = [(NodeId(1), NodeId(2))];
    let (_, pos) = crate::mixer::plan::transition_order(song.graph(), &now, &old).unwrap();
    assert!(pos[1] < pos[0], "2 renders first: {pos:?}");
}
