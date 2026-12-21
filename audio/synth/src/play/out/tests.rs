//! What the output promises, held three ways: the callback's mixer alone
//! (no threads: exact), a manual output (time driven by hand), and a whole
//! output on the stand-in device (the test plays the device's callback).
//!
//! Waits on another thread are bounded by tries, never asserted on: the
//! gate's per-test limit ends one that does not come.

use super::*;
use crate::play::device::test_device::{self, Remote, until};
use assert_no_alloc::{assert_no_alloc, violation_count};
use std::thread::ThreadId;

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

/// A synth that adds `level` to every sample, counts its runs and says
/// which thread dropped it.
struct Tone {
    level: f32,
    runs: Arc<AtomicUsize>,
    dropped_on: Arc<Mutex<Option<ThreadId>>>,
}

impl Tone {
    fn new(level: f32) -> Tone {
        Tone {
            level,
            runs: Arc::default(),
            dropped_on: Arc::default(),
        }
    }
}

impl Source for Tone {
    fn add(&mut self, out: &mut [f32]) {
        self.runs.fetch_add(1, Ordering::SeqCst);
        for s in out {
            *s += self.level;
        }
    }
}

impl Drop for Tone {
    fn drop(&mut self) {
        if let Ok(mut on) = self.dropped_on.lock() {
            *on = Some(std::thread::current().id());
        }
    }
}

/// A deck whose frame `n` (from 1) is `n / 100,000` left and minus that
/// right: every frame is its own, none is silence, all are under the knee.
struct Ramp(u64);

impl Ramp {
    fn frame(n: u64) -> [f32; 2] {
        let v = n as f32 * 1e-5;
        [v, -v]
    }
}

impl Render for Ramp {
    fn render(&mut self, out: &mut [f32]) {
        for frame in out.chunks_mut(2) {
            self.0 += 1;
            frame.copy_from_slice(&Ramp::frame(self.0));
        }
    }
}

/// Checks that every sounding frame of `heard` is the ramp's next one.
fn follows(heard: &[f32], next: &mut u64) {
    for frame in heard.chunks(2) {
        if frame != [0.0, 0.0] {
            *next += 1;
            assert_eq!(frame, Ramp::frame(*next), "frame {next} of the deck");
        }
    }
}

/// The callback's mixer on a bench: its queue's and its trash's far ends.
struct Bench {
    mixer: Mixer,
    send: Producer<Command>,
    trash: Consumer<Trash>,
    stats: Arc<Stats>,
}

fn bench() -> Bench {
    let (send, taken) = RingBuffer::new(QUEUE);
    let (thrown, trash) = RingBuffer::new(TRASH);
    let stats = Arc::new(Stats::new());
    Bench {
        mixer: Mixer::new(taken, thrown, Arc::clone(&stats)),
        send,
        trash,
        stats,
    }
}

impl Bench {
    fn play(&mut self, clip: &Clip, hear: Hear) {
        assert!(self.send.push(Command::Play(clip.clone(), hear)).is_ok());
    }

    fn add(&mut self, source: impl Source + 'static) -> Arc<AtomicBool> {
        let gone = Arc::new(AtomicBool::new(false));
        let command = Command::Add(Box::new(source), Arc::clone(&gone), false);
        assert!(self.send.push(command).is_ok());
        gone
    }

    /// One callback of `frames` over music that is `music` everywhere,
    /// inside a scope where allocating or freeing fails the test.
    fn fill(&mut self, frames: usize, music: f32) -> Vec<f32> {
        let mut out = vec![0.0f32; frames * 2];
        // The workspace builds assert_no_alloc to count and warn, not to
        // abort: the count is what fails the test.
        let before = violation_count();
        assert_no_alloc(|| self.mixer.fill(&mut out, |m| m.fill(music)));
        assert_eq!(violation_count(), before, "the callback allocated or freed");
        out
    }

    fn voices(&self) -> usize {
        self.stats.voices.load(Ordering::Relaxed)
    }

    fn sources(&self) -> usize {
        self.stats.sources.load(Ordering::Relaxed)
    }

    /// Drops what the callback let go of, as the music thread does.
    fn empty_trash(&mut self) -> usize {
        std::iter::from_fn(|| self.trash.pop().ok()).count()
    }
}

/// An output on the stand-in device.
fn rig() -> (Out, Remote) {
    let remote = Remote::default();
    let device = remote.clone();
    let out = Out::threaded(move |source, begun| {
        test_device::stream_told(&device, SR as u32, source, begun)
    });
    (out, remote)
}

/// An output on the stand-in device playing `deck`, at a known start: the
/// music thread fills the ring with silence before a deck can be attached
/// and then rests until the device takes some, so this waits for that,
/// attaches the deck and plays the silence out. From here every frame the
/// device gets is the deck's, and [`played`] starts at [`LEAD`].
fn playing<T: Render + 'static>(deck: T) -> (Out, Remote, Music<T>) {
    let (out, remote) = rig();
    assert!(
        until(|| {
            out.inner.stats.primed.load(Ordering::Relaxed)
                && out.clock().rendering() == (LEAD - CHUNK) as u64
        }),
        "the ring is full of silence"
    );
    let music = out.music(deck);
    assert!(remote.pull(LEAD).iter().all(|s| *s == 0.0));
    assert_eq!((played(&out), out.underruns()), (LEAD as u64, 0));
    (out, remote, music)
}

fn played(out: &Out) -> u64 {
    out.inner.stats.played.load(Ordering::Acquire)
}

/// Waits until the ring holds `frames` of `music`'s deck for the device.
fn ahead<T>(out: &Out, music: &Music<T>, frames: usize) {
    // `upto` is told a moment before its chunk is in the ring: ask for a
    // chunk more than is needed.
    let want = (frames + CHUNK) as u64;
    assert!(
        until(|| { music.upto.load(Ordering::Acquire) >= played(out) + want }),
        "the music is rendered ahead"
    );
}

// ---- small things ----

#[test]
fn the_curve_keeps_quiet_sound_as_it_is_and_loud_sound_under_full_scale() {
    let mut last = -1.0f32;
    for i in -5000..=5000 {
        let x = i as f32 * 0.01;
        let y = soft(x);
        assert!(y.abs() <= 1.0, "soft({x}) = {y}");
        assert!(y >= last, "the curve never turns back: soft({x}) = {y}");
        assert_eq!(soft(-x), -y, "the same both ways");
        if x.abs() <= 0.7 {
            assert_eq!(y, x);
        } else {
            assert!(y.abs() < x.abs() && y.abs() > 0.7, "soft({x}) = {y}");
        }
        last = y;
    }
    assert!(near(soft(0.7001), 0.7001), "no step at the knee");
    assert_eq!(soft(f32::INFINITY), 1.0);
    assert_eq!(soft(f32::NEG_INFINITY), -1.0);
    assert_eq!(soft(f32::MAX), 1.0);
}

#[test]
fn a_knob_gives_every_holder_the_number_last_set() {
    assert_eq!(Knob::default().get(), 0.0);
    let knob = Knob::new(0.25);
    let other = knob.clone();
    assert_eq!(other.get(), 0.25);
    for v in [1.0, -0.0, f32::MAX, f32::MIN_POSITIVE] {
        other.set(v);
        assert_eq!(knob.get().to_bits(), v.to_bits());
    }
}

#[test]
fn a_clip_is_as_long_as_asked_and_made_of_the_function_at_each_sample() {
    let clip = Clip::render(0.5, |t| t);
    assert_eq!(clip.0.len(), (SR * 0.5) as usize);
    assert!(near(clip.seconds(), 0.5));
    for (i, s) in clip.0.iter().enumerate().step_by(997) {
        assert_eq!(*s, i as f32 / SR);
    }
    for none in [0.0, -1.0, f32::NAN, f32::NEG_INFINITY] {
        let mut calls = 0;
        let clip = Clip::render(none, |_| {
            calls += 1;
            0.0
        });
        assert_eq!((clip.seconds(), calls), (0.0, 0), "{none} seconds");
    }
    assert!(near(Clip::new(vec![0.0; 441]).seconds(), 0.01));
    let plain = Hear::default();
    assert_eq!(
        (plain.gain, plain.pan, plain.pitch, plain.delay),
        (1.0, 0.0, 1.0, 0.0)
    );
}

#[test]
fn the_silent_clock_owes_whole_chunks_never_more_than_the_time_that_passed() {
    let cap = (CATCH_UP * f64::from(SR)) as u64 / CHUNK as u64;
    for secs in [0.0, 1e-4, 0.01, 0.2, 1.0, 3600.0, 1e12] {
        for done in [0u64, 1, 255, 256, 44_100, u64::MAX / 2] {
            let owed = chunks_owed(secs, done);
            assert!(owed <= cap, "at most a quarter second at once");
            let passed = secs * f64::from(SR) - done as f64;
            assert!(
                (owed * CHUNK as u64) as f64 <= passed.max(0.0),
                "{secs} s, {done} done: {owed} chunks owed"
            );
        }
    }
    // Paid as it is owed, the decks stay within a chunk of the time; after
    // a stall the rest is still owed, and is paid back in the calls after.
    let (mut secs, mut done) = (0.0f64, 0u64);
    for i in 0..4000u64 {
        secs += 0.0005 + (i % 7) as f64 * 0.0007;
        done += chunks_owed(secs, done) * CHUNK as u64;
        let behind = secs * f64::from(SR) - done as f64;
        assert!(
            (0.0..CHUNK as f64).contains(&behind),
            "{behind} frames behind"
        );
    }
    secs += 10.0;
    let mut calls = 0;
    while secs * f64::from(SR) - done as f64 >= CHUNK as f64 {
        let owed = chunks_owed(secs, done);
        assert!(owed > 0 && owed <= cap);
        done += owed * CHUNK as u64;
        calls += 1;
    }
    assert!(
        calls >= 40,
        "ten seconds come back a quarter second at a time"
    );
}

// ---- the callback's mixer ----

#[test]
fn a_voice_is_as_loud_panned_as_in_the_middle() {
    let clip = Clip::new(vec![1.0; 64]);
    for gain in [0.1f32, 0.5] {
        for pan in [-7.0f32, -1.0, -0.6, -0.2, 0.0, 0.3, 0.9, 1.0, 4.0] {
            let mut b = bench();
            let hear = Hear {
                gain,
                pan,
                ..Hear::default()
            };
            b.play(&clip, hear);
            let out = b.fill(32, 0.0);
            let (l, r) = (out[0], out[1]);
            assert!(near(l * l + r * r, gain * gain), "pan {pan}: {l} {r}");
            assert!(l >= -1e-6 && r >= -1e-6);
            match pan {
                p if p <= -1.0 => assert!(near(r, 0.0) && near(l, gain), "all left"),
                p if p >= 1.0 => assert!(near(l, 0.0) && near(r, gain), "all right"),
                p if p < 0.0 => assert!(l > r),
                p if p > 0.0 => assert!(r > l),
                _ => assert!(near(l, r)),
            }
            assert!(
                out.chunks(2).all(|f| f == [l, r]),
                "the same through the clip"
            );
        }
    }
}

#[test]
fn a_voice_starts_after_its_delay_to_the_frame_whatever_the_callbacks_size() {
    let clip = Clip::new(vec![0.5; 2000]);
    for delay in [-3.0f32, 0.0, 0.001, 0.01, 0.1234] {
        let mut b = bench();
        let hear = Hear {
            delay,
            pan: -1.0,
            ..Hear::default()
        };
        b.play(&clip, hear);
        let mut heard = Vec::new();
        let mut size = 1;
        while heard.len() < 2 * 9000 {
            heard.extend(b.fill(size, 0.0));
            size = (size * 5 + 3) % 701;
        }
        let first = heard.chunks(2).position(|f| f[0] != 0.0);
        let sounding = heard.chunks(2).filter(|f| f[0] != 0.0).count();
        assert_eq!(first, Some((delay.max(0.0) * SR) as usize), "delay {delay}");
        assert_eq!(sounding, 2000, "and plays whole, once");
        assert_eq!(b.voices(), 0);
    }
}

#[test]
fn pitch_is_the_speed_a_clip_is_read_at() {
    let samples: Vec<f32> = (0..200).map(|i| i as f32 * 0.001).collect();
    let clip = Clip::new(samples.clone());
    for pitch in [0.25f32, 0.5, 1.0, 2.0, 3.7] {
        let mut b = bench();
        let hear = Hear {
            pitch,
            pan: -1.0,
            ..Hear::default()
        };
        b.play(&clip, hear);
        let out = b.fill(1000, 0.0);
        let (mut at, mut frames) = (0.0f64, 0);
        for frame in out.chunks(2) {
            let i = at as usize;
            let want = match samples.get(i) {
                Some(a) => {
                    frames += 1;
                    let b = samples.get(i + 1).copied().unwrap_or(0.0);
                    a + (b - a) * (at - i as f64) as f32
                }
                None => 0.0,
            };
            assert!(
                near(frame[0], want) && near(frame[1], 0.0),
                "pitch {pitch}: {frame:?} for {want}"
            );
            at += f64::from(pitch);
        }
        assert_eq!(frames, (200.0 / f64::from(pitch)).ceil() as usize);
        assert_eq!(b.voices(), 0, "pitch {pitch}: over within the callback");
    }
}

#[test]
fn a_voice_that_cannot_move_through_its_clip_does_not_hold_a_place() {
    let clip = Clip::new(vec![0.5; 100]);
    for pitch in [0.0f32, -1.0, f32::NAN] {
        let mut b = bench();
        let hear = Hear {
            pitch,
            ..Hear::default()
        };
        b.play(&clip, hear);
        b.fill(16, 0.0);
        assert_eq!(b.voices(), 0, "pitch {pitch}");
    }
    let mut b = bench();
    b.play(&Clip::new(Vec::new()), Hear::default());
    assert!(b.fill(16, 0.0).iter().all(|s| *s == 0.0));
    assert_eq!(b.voices(), 0, "an empty clip is over at once");
}

#[test]
fn sounds_past_the_voices_are_let_go_and_none_is_freed_on_the_callback() {
    let clip = Clip::new(vec![0.01; 5000]);
    let mut b = bench();
    for _ in 0..VOICES + 10 {
        b.play(&clip, Hear::default());
    }
    b.fill(8, 0.0);
    assert_eq!(b.voices(), VOICES);
    assert_eq!(
        Arc::strong_count(&clip.0),
        1 + VOICES + 10,
        "all still held"
    );
    assert_eq!(b.empty_trash(), 10);
    assert_eq!(Arc::strong_count(&clip.0), 1 + VOICES);
    b.fill(5000, 0.0);
    assert_eq!(b.voices(), 0);
    assert_eq!(b.empty_trash(), VOICES);
    assert_eq!(Arc::strong_count(&clip.0), 1, "every sound came back");
}

#[test]
fn synths_run_until_taken_off_and_past_the_most_are_never_run() {
    let mut b = bench();
    let mut handles = Vec::new();
    for _ in 0..SOURCES + 4 {
        let tone = Tone::new(0.01);
        let runs = Arc::clone(&tone.runs);
        handles.push((b.add(tone), runs));
    }
    // One taken off before the callback ever saw it.
    let early = Tone::new(0.5);
    let early_runs = Arc::clone(&early.runs);
    b.add(early).store(true, Ordering::Relaxed);

    let out = b.fill(4, 0.25);
    assert_eq!(b.sources(), SOURCES);
    let want = 0.25 + 0.01 * SOURCES as f32;
    assert!(out.iter().all(|s| near(*s, want)), "on top of the music");
    assert_eq!(early_runs.load(Ordering::SeqCst), 0);
    let ran: Vec<usize> = handles
        .iter()
        .map(|(_, r)| r.load(Ordering::SeqCst))
        .collect();
    assert_eq!(ran.iter().filter(|r| **r == 1).count(), SOURCES);
    assert_eq!(ran.iter().filter(|r| **r == 0).count(), 4);
    assert_eq!(b.empty_trash(), 5, "the five not taken in are handed back");

    for (gone, _) in handles.iter().take(3) {
        gone.store(true, Ordering::Relaxed);
    }
    let out = b.fill(4, 0.0);
    assert_eq!(b.sources(), SOURCES - 3);
    assert!(out.iter().all(|s| near(*s, 0.01 * (SOURCES - 3) as f32)));
    assert_eq!(b.empty_trash(), 3);
}

#[test]
fn a_callback_takes_in_a_bounded_number_of_commands() {
    let clip = Clip::new(vec![0.0; 4]);
    let mut b = bench();
    for _ in 0..200 {
        b.play(&clip, Hear::default());
    }
    assert_eq!(b.send.slots(), QUEUE - 200);
    b.fill(1, 0.0);
    assert_eq!(b.send.slots(), QUEUE - 200 + DRAIN);
    b.empty_trash();
    b.fill(1, 0.0);
    assert_eq!(b.send.slots(), QUEUE - 200 + 2 * DRAIN);
}

#[test]
fn with_no_room_to_hand_things_back_the_callback_keeps_them_and_takes_nothing_in() {
    let mut b = bench();
    let tone = Tone::new(0.1);
    let dropped_on = Arc::clone(&tone.dropped_on);
    let gone = b.add(tone);
    assert!(near(b.fill(2, 0.0)[0], 0.1));

    // Fill the way back: sounds that are over at once, never collected.
    let empty = Clip::new(Vec::new());
    while b.mixer.trash.slots() > 0 {
        for _ in 0..DRAIN.min(b.mixer.trash.slots()) {
            b.play(&empty, Hear::default());
        }
        b.fill(1, 0.0);
    }
    let clip = Clip::new(vec![0.05; 64]);
    for _ in 0..10 {
        b.play(&clip, Hear::default());
    }
    gone.store(true, Ordering::Relaxed);
    let waiting = b.send.slots();
    let out = b.fill(8, 0.0);
    assert!(
        out.iter().all(|s| *s == 0.0),
        "the synth taken off is not run"
    );
    assert_eq!(b.sources(), 1, "but kept: there is nowhere to hand it");
    assert_eq!(b.send.slots(), waiting, "and no command is taken in");
    assert!(dropped_on.lock().unwrap().is_none());

    assert_eq!(b.empty_trash(), TRASH);
    let out = b.fill(8, 0.0);
    assert_eq!((b.sources(), b.voices()), (0, 10));
    assert!(out[0] > 0.0);
    assert_eq!(b.empty_trash(), 1);
    assert!(
        dropped_on.lock().unwrap().is_some(),
        "dropped by who empties it"
    );
}

#[test]
fn the_music_goes_down_under_the_effects_as_far_as_the_duck_says() {
    let ms = |t: f32| (t * SR / 1000.0) as usize;
    let last = |out: &[f32]| out[out.len() - 1];
    // No duck: the effect lies on the music as it is (0.4 + 0.2).
    let mut b = bench();
    let effect = b.add(Tone::new(0.2));
    assert!(near(last(&b.fill(ms(500.0), 0.4)), 0.6));

    // All the way: an effect at 0.2 of the 0.5 that silences the music
    // takes it down by 0.4 of itself: 0.4 * 0.6 + 0.2 = 0.44. In about
    // 5 ms (within 0.005 after 20).
    let mut b = bench();
    b.mixer.levels.duck.set(1.0);
    let effect_on = b.add(Tone::new(0.2));
    let soon = last(&b.fill(ms(20.0), 0.4));
    assert!((soon - 0.44).abs() < 0.005, "{soon}");
    let settled = b.fill(ms(1000.0), 0.4);
    assert!(near(last(&settled), 0.44), "{}", last(&settled));
    // Half the depth: down by 0.2 of itself: 0.4 * 0.8 + 0.2 = 0.52.
    b.mixer.levels.duck.set(0.5);
    assert!(near(last(&b.fill(ms(10.0), 0.4)), 0.52));
    // The effect gone, the music comes back over about 250 ms, not at once.
    b.mixer.levels.duck.set(1.0);
    b.fill(ms(1000.0), 0.4);
    effect_on.store(true, Ordering::Relaxed);
    let back = b.fill(ms(50.0), 0.4);
    assert!(last(&back) < 0.3, "back at once: {}", last(&back));
    assert!(near(last(&b.fill(ms(3000.0), 0.4)), 0.4));
    drop(effect);
}

#[test]
fn the_music_volume_turns_down_only_the_music_and_the_master_everything() {
    let mut b = bench();
    b.add(Tone::new(0.2));
    assert!(b.fill(64, 0.4).iter().all(|s| near(*s, 0.6)));

    // The music glides away, in steps too small to click; the synth stays.
    b.mixer.levels.music.set(0.0);
    let out = b.fill(SR as usize, 0.4);
    let mut last = 0.6f32;
    for frame in out.chunks(2) {
        assert!(frame[0] <= last && last - frame[0] <= 0.4 / 441.0 + 1e-6);
        assert_eq!(frame[0], frame[1]);
        last = frame[0];
    }
    assert!(near(last, 0.2), "{last}");

    b.mixer.levels.music.set(1.0);
    b.mixer.levels.volume.set(0.5);
    let out = b.fill(SR as usize, 0.4);
    assert!(near(out[out.len() - 1], 0.3), "the master halves both");

    b.mixer.levels.volume.set(0.0);
    let out = b.fill(SR as usize, 0.4);
    assert!(near(out[out.len() - 1], 0.0), "and silences both");

    // Turned up past full scale the mix presses into the top: no clipping.
    b.mixer.levels.volume.set(40.0);
    let out = b.fill(SR as usize, 0.4);
    assert!(out.iter().all(|s| (0.0..=1.0).contains(s)));
    assert!(out[out.len() - 1] > 0.99);
}

#[test]
fn nothing_that_is_not_a_number_reaches_the_device() {
    let mut b = bench();
    let wild = Clip::new(vec![
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1e30,
        -1e30,
    ]);
    b.play(&wild, Hear::default());
    b.play(
        &wild,
        Hear {
            pitch: 0.3,
            pan: 0.5,
            ..Hear::default()
        },
    );
    let gone = b.add(Tone::new(f32::NAN));
    for music in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX, 0.3] {
        let out = b.fill(4, music);
        assert!(
            out.iter().all(|s| s.is_finite() && s.abs() <= 1.0),
            "music {music}: {out:?}"
        );
    }
    // Once the bad sound is gone the mix is back as it was: nothing the
    // mixer keeps from one callback to the next was spoiled.
    gone.store(true, Ordering::Relaxed);
    b.fill(64, 0.3);
    assert_eq!(b.voices(), 0);
    assert!(b.fill(64, 0.3).iter().all(|s| near(*s, 0.3)));
}

#[test]
fn a_busy_callback_allocates_and_frees_nothing() {
    // Bench::fill runs the mixer where allocating fails the test; here it
    // does everything at once: sounds start and end, synths come and go,
    // some are refused, the way back fills up and is emptied.
    let mut b = bench();
    let clips: Vec<Clip> = (1..6).map(|i| Clip::new(vec![0.01; i * 97])).collect();
    let mut handles = Vec::new();
    for round in 0..120usize {
        for (i, clip) in clips.iter().enumerate() {
            if b.send.slots() > 2 {
                let hear = Hear {
                    gain: 0.5,
                    pan: i as f32 * 0.4 - 1.0,
                    pitch: 0.5 + (round % 5) as f32 * 0.5,
                    delay: (round % 3) as f32 * 0.002,
                };
                b.play(clip, hear);
            }
        }
        if round % 3 == 0 && b.send.slots() > 2 {
            handles.push(b.add(Tone::new(0.001)));
        }
        if round % 4 == 0 && !handles.is_empty() {
            handles.remove(0).store(true, Ordering::Relaxed);
        }
        let out = b.fill(1 + (round * 37) % 300, 0.1);
        assert!(out.iter().all(|s| s.is_finite() && s.abs() < 1.0));
        if round % 10 == 9 {
            b.empty_trash();
        }
    }
    assert!(b.voices() <= VOICES && b.sources() <= SOURCES);
}

#[test]
fn an_allocation_or_a_free_on_the_callback_would_be_counted() {
    // What the bench's check rests on: inside the guarded scope an
    // allocation and a free are each seen.
    let before = violation_count();
    let kept = assert_no_alloc(|| vec![0u8; 64]);
    assert!(violation_count() > before, "an allocation is counted");
    let before = violation_count();
    assert_no_alloc(|| drop(kept));
    assert!(violation_count() > before, "a free is counted");
}

// ---- a manual output ----

#[test]
fn a_manual_output_renders_every_deck_only_when_told() {
    let out = Out::manual();
    assert!(out.is_manual() && !out.audible());
    assert_eq!(
        (out.state(), out.latency(), out.heard()),
        (None, None, Some(0.0))
    );
    let a = out.music(Ramp(0));
    assert_eq!(out.decks(), 1);
    assert!(a.out().is_manual());

    let first = out.advance(441);
    assert_eq!(first.len(), 441 * 2);
    let mut next = 0;
    follows(&first, &mut next);
    assert_eq!(next, 441);
    assert_eq!(out.heard(), Some(441.0));

    // Decks render a chunk at a time, as on the music thread: the clock
    // says where the last chunk rendered starts.
    let chunk = CHUNK as u64;
    assert_eq!((out.clock().now(), out.clock().rendering()), (chunk, chunk));
    out.advance(22_050);
    let last = 441 + 22_050 / chunk * chunk;
    assert_eq!((out.clock().now(), out.clock().rendering()), (last, last));
    assert_eq!(out.heard(), Some(441.0 + 22_050.0));
    assert!(out.advance(0).is_empty());

    // Every deck plays, summed: a second ramp doubles the first.
    let b = out.music(Ramp(441 + 22_050));
    assert_eq!(out.decks(), 2);
    let both = out.advance(4);
    let n = (441 + 22_050 + 1) as f32 * 1e-5;
    assert!(near(both[0], 2.0 * n), "{} for {}", both[0], 2.0 * n);

    // Effects and synths are heard in the next advance, as on a device.
    assert!(out.play(&Clip::new(vec![0.5; 8]), Hear::default()));
    let tone = out.add(Tone::new(0.25));
    assert!(tone.sounding());
    out.advance(4);
    assert_eq!(out.sounding(), (1, 1));
    drop(tone);
    out.advance(16);
    assert_eq!(
        out.sounding(),
        (0, 0),
        "the clip ended, the synth taken off"
    );
    assert_eq!((out.underruns(), a.lag()), (0, None));

    drop(b);
    assert_eq!(out.decks(), 1, "a dropped deck is taken off");
    drop(a);
    assert_eq!(out.decks(), 0);
}

#[test]
fn a_deck_is_reached_under_its_lock_and_never_waited_for_by_try_with() {
    let out = Out::manual();
    let music_before = out.music(Ramp(0));
    assert_eq!(
        music_before.with(|d| std::mem::replace(&mut d.0, 100)),
        Some(0)
    );
    assert_eq!(music_before.try_with(|d| d.0), Some(100));
    {
        let held = music_before.lock().expect("the deck");
        assert_eq!(held.0, 100);
        assert_eq!(
            music_before.try_with(|d| d.0),
            None,
            "held elsewhere: not waited for"
        );
    }
    assert_eq!(out.advance(44)[0], Ramp::frame(101)[0], "changes are heard");

    // A deck shared with a window renders through the same lock.
    let shared = Arc::new(Mutex::new(Ramp(0)));
    let _shared = out.music(Arc::clone(&shared));
    drop(music_before);
    out.advance(441);
    assert_eq!(shared.lock().unwrap().0, 441);
}

// ---- a whole output on the stand-in device ----

#[test]
fn music_reaches_the_device_whole_and_in_order_and_the_clocks_agree() {
    let (out, remote, music) = playing(Ramp(0));
    let clock = out.clock();
    let (mut next, mut size) = (0u64, 300usize);
    for _ in 0..30 {
        ahead(&out, &music, size);
        let before = played(&out);
        let heard = remote.pull(size);
        follows(&heard, &mut next);
        assert_eq!(played(&out), before + size as u64);
        assert_eq!(clock.now(), before, "the callback's first frame");
        assert!(
            clock.rendering() + CHUNK as u64 >= clock.now(),
            "decks are ahead"
        );
        let h = out.heard().expect("it is playing");
        assert!((before as f64..=(before + size as u64) as f64).contains(&h));
        let lag = music.lag().expect("it is playing");
        let most = (LEAD + CHUNK + size) as f32 / SR;
        assert!((0.0..=most + 1e-4).contains(&lag), "{lag} s rendered ahead");
        size = 1 + (size * 7) % 900;
    }
    assert!(next > 5000, "the deck was heard");
    assert_eq!(out.underruns(), 0);
    assert_eq!(out.state(), Some(State::Playing));
    assert!(out.audible() && !out.is_manual());
}

#[test]
fn a_callback_that_outruns_the_music_gets_a_gap_and_loses_none_of_it() {
    let (out, remote, music) = playing(Ramp(0));
    ahead(&out, &music, 512);
    let mut next = 0u64;
    // More than is kept ready for a device that never asked for as much.
    let heard = remote.pull(LEAD * 2);
    follows(&heard, &mut next);
    assert_eq!(out.underruns(), 1);
    assert_eq!(
        out.late().chunks,
        0,
        "a device's gap is an underrun, and not a late chunk as well"
    );
    assert!(
        next > 0 && next <= lead(LEAD) as u64,
        "what there was, was played"
    );
    assert_eq!(played(&out), LEAD as u64 + next, "and only that is counted");
    let tail = &heard[2 * lead(LEAD)..];
    assert!(tail.iter().all(|s| *s == 0.0), "the rest is silence");
    for _ in 0..4 {
        ahead(&out, &music, 256);
        follows(&remote.pull(256), &mut next);
    }
    assert_eq!(out.underruns(), 1);
    assert_eq!(
        played(&out),
        LEAD as u64 + next,
        "the music goes on from there"
    );
    // A device that asks for so much is kept ready for it from then on:
    // every one of its long buffers is whole.
    for _ in 0..3 {
        ahead(&out, &music, LEAD * 2);
        let heard = remote.pull(LEAD * 2);
        let before = next;
        follows(&heard, &mut next);
        assert_eq!(next - before, 2 * LEAD as u64, "no gap in it");
    }
    assert_eq!(out.underruns(), 1);
    // The device goes and comes back with short buffers: the stream that
    // begins says anew what it asks for, and is kept the lead ahead and
    // no further.
    remote.lose();
    assert!(until(
        || out.state() == Some(State::Playing) && remote.opens() > 1
    ));
    for _ in 0..8 {
        remote.pull(256);
    }
    assert_eq!(out.inner.stats.wanted.load(Ordering::Relaxed), 256);
}

/// What is kept ready: the lead for a device with short buffers, and a
/// chunk more than a device asks for where that is more, in whole
/// chunks, never more than the ring holds.
#[test]
fn the_ring_is_kept_as_full_as_the_device_asks_for() {
    assert_eq!(lead(0), LEAD);
    assert_eq!(lead(LEAD - CHUNK), LEAD);
    assert_eq!(lead(LEAD - CHUNK + 1), LEAD + CHUNK);
    assert_eq!(lead(LEAD), LEAD + CHUNK);
    assert_eq!(lead(2 * LEAD), 2 * LEAD + CHUNK);
    assert_eq!(lead(usize::MAX), RING);
    assert_eq!(RING % CHUNK, 0);
}

#[test]
fn effects_and_synths_are_heard_on_the_device_and_dropped_off_its_thread() {
    let (out, remote) = rig();
    let clip = Clip::new(vec![0.25; 100]);
    assert!(out.play(&clip, Hear::default()));
    let heard = remote.pull(50);
    let level = 0.25 * std::f32::consts::FRAC_PI_4.cos();
    assert!(heard.iter().all(|s| near(*s, level)), "{:?}", &heard[..4]);
    assert_eq!(out.sounding(), (1, 0));
    remote.pull(100);
    assert_eq!(out.sounding(), (0, 0));

    let tone = Tone::new(0.5);
    let dropped_on = Arc::clone(&tone.dropped_on);
    let sound = out.add(tone);
    assert!(sound.sounding());
    assert!(remote.pull(8).iter().all(|s| near(*s, 0.5)));
    assert_eq!(out.sounding(), (0, 1));

    // The master volume is a number the callback reads.
    out.volume(0.0);
    let quiet = remote.pull(SR as usize);
    assert!(near(quiet[quiet.len() - 1], 0.0));
    out.volume(1.0);
    remote.pull(SR as usize);

    drop(sound);
    assert!(
        remote.pull(8).iter().all(|s| *s == 0.0),
        "taken off at once"
    );
    assert_eq!(out.sounding(), (0, 0));
    assert!(
        until(|| { dropped_on.lock().unwrap().is_some() }),
        "the synth is dropped"
    );
    let dropper = dropped_on.lock().unwrap().expect("dropped");
    assert_ne!(
        dropper,
        std::thread::current().id(),
        "not where the callback ran"
    );
}

#[test]
fn a_full_queue_refuses_and_says_so() {
    let (out, remote) = rig();
    let clip = Clip::new(vec![0.01; 8]);
    for i in 0..QUEUE {
        assert!(out.play(&clip, Hear::default()), "sound {i} fits");
    }
    assert!(!out.play(&clip, Hear::default()), "one more does not");
    let refused = out.add(Tone::new(0.1));
    assert!(!refused.sounding());
    drop(refused);
    remote.pull(4);
    assert!(
        out.play(&clip, Hear::default()),
        "room again after a callback"
    );
    assert!(out.add(Tone::new(0.1)).sounding());
}

#[test]
fn a_sound_whose_numbers_are_not_numbers_is_refused() {
    let (out, remote) = rig();
    let clip = Clip::new(vec![0.25; 64]);
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let plain = Hear::default();
        for hear in [
            Hear { gain: bad, ..plain },
            Hear { pan: bad, ..plain },
            Hear {
                pitch: bad,
                ..plain
            },
            Hear {
                delay: bad,
                ..plain
            },
        ] {
            assert!(!out.play(&clip, hear), "{hear:?}");
        }
    }
    remote.pull(8);
    assert_eq!(out.sounding(), (0, 0), "none of them holds a voice");

    // A volume is the last number said: what is not a number says nothing.
    out.volume(0.5);
    out.music_volume(0.25);
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        out.volume(bad);
        out.music_volume(bad);
        assert_eq!(out.inner.levels.volume.get(), 0.5);
        assert_eq!(out.inner.levels.music.get(), 0.25);
    }
    out.volume(-3.0);
    out.music_volume(-3.0);
    assert_eq!(
        out.inner.levels.volume.get(),
        0.0,
        "below silence is silence"
    );
    assert_eq!(out.inner.levels.music.get(), 0.0);
}

#[test]
fn the_whole_device_callback_allocates_and_frees_nothing() {
    // Not the mixer alone: the device's callback as the device module runs it, into
    // play's (the ring read, the clocks told, the mixer), with music in
    // the ring, sounds starting and ending and a synth taken off.
    let (out, remote, _music) = playing(Ramp(0));
    let clip = Clip::new(vec![0.01; 700]);
    let mut sound = Some(out.add(Tone::new(0.01)));
    let mut buf = vec![0.0f32; 1024];
    for round in 0..60 {
        assert!(out.play(&clip, Hear::default()), "playing, so heard");
        if round == 30 {
            sound = None;
        }
        let before = violation_count();
        assert_no_alloc(|| remote.pull_into(&mut buf));
        assert_eq!(
            violation_count(),
            before,
            "round {round}: the device callback allocated or freed"
        );
    }
    assert!(sound.is_none());
    assert_eq!(out.sounding().1, 0, "the synth was taken off");
}

#[test]
fn a_synth_is_taken_off_and_a_volume_arrives_with_the_queue_full() {
    // Neither is a command: a burst of effects that fills the queue
    // cannot hold them up.
    let (out, remote, _music) = playing(Ramp(0));
    let sound = out.add(Tone::new(0.1));
    remote.pull(8);
    assert_eq!(out.sounding().1, 1);
    let silent = Clip::new(vec![0.0; 64]);
    let fill = |out: &Out| while out.play(&silent, Hear::default()) {};

    fill(&out);
    drop(sound);
    let after = remote.pull(8);
    assert_eq!(out.sounding().1, 0, "taken off with the queue full");
    assert!(
        after.iter().all(|s| s.abs() < 0.05),
        "and not heard: {after:?}"
    );

    // The deck alone now. Its own volume, then the master's.
    for set in [Out::music_volume as fn(&Out, f32), Out::volume] {
        fill(&out);
        set(&out, 0.0);
        let mut last = vec![1.0];
        for _ in 0..40 {
            ahead(&out, &_music, 512);
            last = remote.pull(512);
        }
        assert!(last.iter().all(|s| s.abs() < 1e-3), "the volume was lost");
        set(&out, 1.0);
    }
}

#[test]
fn effects_are_refused_while_the_device_is_away_and_heard_once_it_is_back() {
    let (out, remote) = rig();
    let clip = Clip::new(vec![0.25; 64]);
    assert!(out.play(&clip, Hear::default()));
    remote.refuse(true);
    remote.lose();
    assert!(
        until(|| out.state() == Some(State::Reopening)),
        "it is being opened again"
    );
    // Nothing piles up to burst out when the device comes back.
    assert!(!out.play(&clip, Hear::default()), "refused while reopening");
    assert!(!out.audible());
    remote.refuse(false);
    assert!(until(|| out.state() == Some(State::Playing)), "it is back");
    remote.pull(256);
    assert_eq!(
        out.sounding().0,
        0,
        "the one sound from before has played out"
    );
    assert!(
        out.play(&clip, Hear::default()),
        "heard once the device is back"
    );
    remote.pull(8);
    assert_eq!(out.sounding().0, 1);
}

/// A deck that counts the frames it is asked for.
struct Count(Arc<AtomicU64>);

impl Render for Count {
    fn render(&mut self, out: &mut [f32]) {
        self.0.fetch_add(out.len() as u64 / 2, Ordering::SeqCst);
    }
}

impl Drop for Count {
    fn drop(&mut self) {
        self.0.store(u64::MAX, Ordering::SeqCst);
    }
}

#[test]
fn with_the_device_gone_for_good_decks_keep_time_and_effects_are_refused() {
    let frames = Arc::new(AtomicU64::new(0));
    let (out, remote, music) = playing(Count(Arc::clone(&frames)));
    ahead(&out, &music, 64);
    remote.pull(64);

    remote.refuse(true);
    remote.lose();
    assert!(
        until(|| { out.state() == Some(State::Failed) }),
        "the device is given up"
    );
    assert!(!out.audible());
    assert!(!out.play(&Clip::new(vec![0.5; 8]), Hear::default()));
    assert_eq!((out.heard(), music.lag()), (None, None));
    let before = frames.load(Ordering::SeqCst);
    assert!(
        until(|| { frames.load(Ordering::SeqCst) >= before + 4 * CHUNK as u64 }),
        "the deck plays on in silence"
    );
    assert_eq!(remote.pull(16), [0.0; 32]);
}

/// A time the test sets by hand, shared with the music thread, which also
/// counts how often the thread has looked at it.
#[derive(Clone, Default)]
struct Hand {
    secs: Arc<AtomicU64>,
    looked: Arc<AtomicUsize>,
}

impl Hand {
    fn set(&self, secs: f64) {
        self.secs.store(secs.to_bits(), Ordering::SeqCst);
    }

    fn get(&self) -> f64 {
        f64::from_bits(self.secs.load(Ordering::SeqCst))
    }

    fn now(&self) -> Now {
        let hand = self.clone();
        Arc::new(move || {
            hand.looked.fetch_add(1, Ordering::SeqCst);
            hand.get()
        })
    }
}

/// A deck that counts its frames and notes if it was ever asked for more
/// than the time that has passed holds.
struct Paced {
    frames: Arc<AtomicU64>,
    hand: Hand,
    ahead: Arc<AtomicBool>,
}

impl Render for Paced {
    fn render(&mut self, out: &mut [f32]) {
        let frames = self
            .frames
            .fetch_add(out.len() as u64 / 2, Ordering::SeqCst)
            + out.len() as u64 / 2;
        if frames as f64 > self.hand.get() * f64::from(SR) {
            self.ahead.store(true, Ordering::SeqCst);
        }
    }
}

#[test]
fn with_no_device_decks_keep_the_time_that_passes_and_never_run_ahead_of_it() {
    // The music thread's clock in silence is a hand the test moves, so the
    // check is on what the thread does with the time, not on how fast this
    // machine is: after each step the deck has every whole chunk the time
    // holds, and it was never asked for a frame past it.
    let hand = Hand::default();
    let out = Out::threaded_at(|_, _| None, hand.now());
    let (frames, ahead) = (
        Arc::new(AtomicU64::new(0)),
        Arc::new(AtomicBool::new(false)),
    );
    let music = out.music(Paced {
        frames: Arc::clone(&frames),
        hand: hand.clone(),
        ahead: Arc::clone(&ahead),
    });
    // The thread starts its silent clock at the first time it reads: let it
    // have read 0, and said so, before the hand moves.
    assert!(begun(&out), "the music thread begins its silent clock");
    for step in 1..=30 {
        let secs = f64::from(step) * 0.1;
        hand.set(secs);
        let owed = (secs * f64::from(SR)) as u64 / CHUNK as u64 * CHUNK as u64;
        assert!(
            until(|| frames.load(Ordering::SeqCst) >= owed || ahead.load(Ordering::SeqCst)),
            "{secs} s: the deck stopped short of {owed} frames (it has {})",
            frames.load(Ordering::SeqCst)
        );
        assert!(
            !ahead.load(Ordering::SeqCst),
            "{secs} s: the deck ran ahead of the time"
        );
    }
    // Three seconds hold this many whole chunks, and the deck has them all.
    let three = (3.0 * f64::from(SR)) as u64 / CHUNK as u64 * CHUNK as u64;
    assert_eq!(frames.load(Ordering::SeqCst), three);
    drop(music);
}

/// A deck that counts its frames and, each time it is told to, stalls in
/// its render: until the hand's time is `to` (which it sets), or with no
/// hand for `secs` of the machine's.
struct Stalls {
    frames: Arc<AtomicU64>,
    stall: Arc<AtomicBool>,
    to: Arc<AtomicU64>,
    secs: f64,
    hand: Option<Hand>,
}

impl Render for Stalls {
    fn render(&mut self, out: &mut [f32]) {
        if self.stall.swap(false, Ordering::SeqCst) {
            match &self.hand {
                Some(hand) => hand.set(f64::from_bits(self.to.load(Ordering::SeqCst))),
                None => std::thread::sleep(Duration::from_secs_f64(self.secs)),
            }
        }
        self.frames
            .fetch_add(out.len() as u64 / 2, Ordering::SeqCst);
    }
}

/// Waits until the music thread of `out` has begun its silent clock, at
/// the hand's 0, and said when its first chunk is due. (That it has looked
/// at the hand is not enough: it may not have read it yet.)
fn begun(out: &Out) -> bool {
    until(|| next_due(out) == A_CHUNK)
}

/// When the next chunk the music thread of `out` has not finished is due.
fn next_due(out: &Out) -> f64 {
    let clock = out.inner.acct().clock;
    clock.map_or(f64::INFINITY, |(since, done)| due_of(since, done))
}

/// The late chunks the music thread of `out` has itself counted: none of
/// them a reading's.
fn counted(out: &Out) -> u64 {
    out.inner.acct().late
}

/// The deadline of chunk `k` (from 1) by a silent clock begun at 0, as the
/// music thread reckons it: the last moment it is in time.
fn deadline(k: u64) -> f64 {
    deadline_of(0.0, (k - 1) * CHUNK as u64)
}

/// A deck whose first render does not return until the test lets it.
struct Held {
    frames: Arc<AtomicU64>,
    entered: Arc<AtomicBool>,
    gate: Option<std::sync::mpsc::Receiver<()>>,
}

impl Render for Held {
    fn render(&mut self, out: &mut [f32]) {
        self.entered.store(true, Ordering::SeqCst);
        if let Some(gate) = self.gate.take() {
            let _ = gate.recv();
        }
        self.frames
            .fetch_add(out.len() as u64 / 2, Ordering::SeqCst);
    }
}

/// A chunk's time, and the moments the tests below look at: the silent
/// clock begins at 0, so chunk `k` (from 1) is due at `k` chunks' time,
/// and is late once the slack, 4 chunks' time, has passed as well. At
/// `at(m)`, half a chunk clear of every such moment, chunks `1..=m - 4`
/// are late and no other.
const A_CHUNK: f64 = CHUNK as f64 / SR as f64;

fn at(m: u64) -> f64 {
    (m as f64 + 0.5) * A_CHUNK
}

/// The deadline itself: a chunk is late when it is more than the slack
/// behind, not at it, the first owed and every one after it alike.
#[test]
fn a_chunk_is_late_past_the_slack_and_not_at_it() {
    assert_eq!(SLACK, 4.0 * A_CHUNK);
    let from = |first: u64| move |j: u64| deadline(first + j);
    assert_eq!(chunks_late(SLACK, |_| SLACK), 0, "at the deadline");
    assert_eq!(chunks_late(SLACK.next_up(), |j| SLACK + j as f64), 1);
    assert_eq!(chunks_late(-1.0, from(1)), 0);
    assert_eq!(chunks_late(1.0, |_| f64::INFINITY), 0, "none is due");
    for m in 0..2000 {
        assert_eq!(chunks_late(at(m), from(1)), m.saturating_sub(4));
    }
    // With chunk `k` exactly on its deadline, the chunks before it are
    // late and it is not, wherever among those owed it stands; a moment
    // later it is too.
    for k in [1, 2, 5, 6, 41, 700, 9001, 1_000_000] {
        let on = deadline(k);
        for first in [1, 2, k / 2, k - 1, k] {
            let first = first.clamp(1, k);
            assert_eq!(chunks_late(on, from(first)), k - first, "{k}");
            let past = chunks_late(on.next_up(), from(first));
            assert_eq!(past, k - first + 1, "{k}");
        }
        assert_eq!(chunks_late(on, from(k + 1)), 0);
    }
    // A clock begun hours in, at no round time: as counted one by one.
    let since = 54_321.987_654_321;
    let after = |done: u64| move |j: u64| deadline_of(since, (done + j) * CHUNK as u64);
    for (done, now) in [(0, 3.0), (7, 0.5), (1000, 9.25), (123_456, 730.001)] {
        let now = since + now;
        let one_by_one = (0..).take_while(|&j| after(done)(j) < now).count() as u64;
        assert_eq!(chunks_late(now, after(done)), one_by_one, "{done}");
        let on = after(done)(one_by_one + 3);
        assert_eq!(chunks_late(on, after(done)), one_by_one + 3);
        assert_eq!(chunks_late(on.next_up(), after(done)), one_by_one + 4);
    }
}

/// The same deadline as the music thread keeps it for a chunk it
/// finishes: one finished exactly the slack behind is in time, one
/// finished the next moment after is late. What is read is the thread's
/// own count, after it has counted the chunk.
#[test]
fn with_no_device_a_chunk_finished_on_its_deadline_is_in_time_and_one_past_it_late() {
    let hand = Hand::default();
    let out = Out::threaded_at(|_, _| None, hand.now());
    let (frames, stall) = (Arc::default(), Arc::new(AtomicBool::new(false)));
    let to = Arc::new(AtomicU64::new(0));
    let music = out.music(Stalls {
        frames: Arc::clone(&frames),
        stall: Arc::clone(&stall),
        to: Arc::clone(&to),
        secs: 0.0,
        hand: Some(hand.clone()),
    });
    assert!(begun(&out));
    // (A chunk is counted before the next is begun.)
    let rendered = |m: u64| until(|| frames.load(Ordering::SeqCst) >= m * CHUNK as u64);
    let mut m = 0;
    for (past, late) in [(false, 0), (true, 1), (false, 1), (true, 2)] {
        // In time up to the chunk before `k`; then `k` begins in time and
        // is finished on its deadline, or the moment after: with it the
        // four chunks due by then, each behind by less.
        let k = m + 20;
        let on = deadline(k);
        for m in m + 1..k {
            hand.set(at(m));
            assert!(rendered(m));
        }
        let end = if past { on.next_up() } else { on };
        to.store(end.to_bits(), Ordering::SeqCst);
        stall.store(true, Ordering::SeqCst);
        hand.set(at(k));
        assert!(rendered(k + 4));
        m = k + 5;
        hand.set(at(m));
        assert!(rendered(m));
        assert_eq!(counted(&out), late, "chunk {k}, past: {past}");
    }
    assert_eq!(out.late().chunks, 2);
    drop(music);
}

/// A write of the accounting, as the music thread makes them, judged at
/// `end`; with it, what it leaves of a silent clock begun at 0 with
/// nothing finished (before a [`Op::Begin`], of no clock): the chunks
/// finished late and the clock.
#[derive(Clone, Copy, Debug)]
enum Op {
    Begin,
    Chunk,
    Retire,
    Wake,
}

type Case = (Op, f64, (u64, Option<(f64, u64)>));

fn cases() -> Vec<Case> {
    let (one, on) = (CHUNK as u64, deadline(30));
    vec![
        (Op::Begin, at(2), (0, Some((at(2), 0)))),
        (Op::Chunk, at(1), (0, Some((0.0, one)))),
        (Op::Chunk, deadline(1), (0, Some((0.0, one)))),
        (Op::Chunk, deadline(1).next_up(), (1, Some((0.0, one)))),
        (Op::Chunk, at(30), (1, Some((0.0, one)))),
        (Op::Retire, at(30), (26, None)),
        (Op::Retire, on, (29, None)),
        (Op::Retire, on.next_up(), (30, None)),
        (Op::Wake, at(30), (0, Some((0.0, 0)))),
    ]
}

/// The late chunks of `acct` at `now`, counted one by one: those finished
/// late, and each chunk not finished whose deadline is before `now`.
fn truth(acct: &Acct, now: f64) -> u64 {
    let owed = acct.clock.map_or(0, |(since, done)| {
        (0..)
            .take_while(|j| deadline_of(since, done + j * CHUNK as u64) < now)
            .count()
    });
    acct.late + owed as u64
}

/// What every write is held to: it leaves what it should, whole; a
/// reading after it, ten chunks later, counts the truth of that at its
/// own time, exactly; and no reading before the write, at a time up to
/// the write's own, had more. So a clock ended at `at(30)`, 26 chunks
/// late, is 26 late at `at(40)` too: what it owed is counted once, by the
/// writer's time, and not on through the reader's.
#[test]
fn every_write_of_the_accounting_leaves_the_truth_and_no_less_than_was_read_before() {
    for (op, end, (late, clock)) in cases() {
        let mut was = Acct::default();
        if !matches!(op, Op::Begin) {
            was.begin(0.0);
        }
        let mut acct = was;
        match op {
            Op::Begin => acct.begin(end),
            Op::Chunk => acct.chunk(end, 0.0),
            Op::Retire => acct.retire(end),
            Op::Wake => acct.wake = acct.wake.max(7),
        }
        assert_eq!((acct.late, acct.clock), (late, clock), "{op:?} at {end}");
        let said = acct.late(Some(at(40)));
        assert_eq!(said.chunks, truth(&acct, at(40)), "{op:?} at {end}");
        let earlier = was.late(Some(end));
        assert_eq!(earlier.chunks, truth(&was, end), "{op:?} at {end}: before");
        assert!(
            said.chunks >= earlier.chunks && said.behind >= earlier.behind,
            "{op:?} at {end}: {earlier:?}, then {said:?}"
        );
    }
}

/// The silent clock owes nothing from before it began: a reading that
/// found no clock yet, and one at the moment the clock begins, differ by
/// nothing, however long the output had been there.
#[test]
fn the_silent_clock_owes_nothing_from_before_it_began() {
    let mut acct = Acct::default();
    let first = acct.late(Some(at(29)));
    assert_eq!((acct.clock, first.chunks), (None, 0));
    acct.begin(at(30));
    assert_eq!(acct.late(Some(at(30))), first);
}

/// The writer and a reader each read their time while they hold the
/// accounting's lock, so the two are in one order: no reading of what
/// was there before a write has a later time than the write judged by,
/// and none after it an earlier one. (The lock is what keeps a write
/// whole; that the time is read under it is what is checked here.)
#[test]
fn the_writer_and_a_reader_read_their_time_under_the_accountings_lock() {
    let out = Out::manual();
    let inner = Arc::downgrade(&out.inner);
    let held: Now = Arc::new(move || {
        let inner = inner.upgrade().unwrap();
        assert!(inner.acct.try_lock().is_err(), "the writer's time");
        at(30)
    });
    assert_eq!(out.inner.account(&held, Acct::begin), at(30));
    assert_eq!(out.inner.acct().clock, Some((at(30), 0)));

    // A silent output's time, asked from this thread, is a reading's.
    let slot: Arc<std::sync::OnceLock<Weak<Inner>>> = Arc::default();
    let (inner, me) = (Arc::clone(&slot), std::thread::current().id());
    let asked = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&asked);
    let out = Out::silent_at(Arc::new(move || {
        if std::thread::current().id() == me
            && let Some(inner) = inner.get().and_then(Weak::upgrade)
        {
            assert!(inner.acct.try_lock().is_err(), "a reader's time");
            count.fetch_add(1, Ordering::SeqCst);
        }
        0.0
    }));
    assert!(slot.set(Arc::downgrade(&out.inner)).is_ok());
    assert_eq!(out.late().chunks, 0);
    assert_eq!(asked.load(Ordering::SeqCst), 1);
}

/// The law a soak with no sound card stands on, for what the music thread
/// itself counts (nothing is read until the end, so nothing here is what
/// a reading added). The time is a hand the test moves. Music that keeps
/// the time has no late chunk. Then one render takes ten chunks' time:
/// every chunk finished more than the slack past its time is counted,
/// once, the stalled one and those that came due behind it, and those
/// finished behind by less are not.
#[test]
fn with_no_device_each_chunk_finished_past_the_slack_is_counted_late_once() {
    let hand = Hand::default();
    let out = Out::threaded_at(|_, _| None, hand.now());
    let (frames, stall) = (Arc::default(), Arc::new(AtomicBool::new(false)));
    let stalled = 10;
    let music = out.music(Stalls {
        frames: Arc::clone(&frames),
        stall: Arc::clone(&stall),
        to: Arc::new(AtomicU64::new(at(61 + stalled).to_bits())),
        secs: 0.0,
        hand: Some(hand.clone()),
    });
    assert!(begun(&out));
    // A chunk is counted before the next is begun: once the frames of
    // chunk `m` are seen, every chunk before it has been.
    let rendered = |m: u64| until(|| frames.load(Ordering::SeqCst) >= m * CHUNK as u64);
    let in_time = 60;
    for m in 1..=in_time {
        hand.set(at(m));
        assert!(rendered(m));
    }
    // Chunk 61 begins at `at(61)` and is finished at `at(71)`, with it
    // chunks 62 to 71, all at that moment: 61 to 67 are more than four
    // chunks behind, 68 to 71 are behind by less.
    stall.store(true, Ordering::SeqCst);
    hand.set(at(in_time + 1));
    assert!(rendered(in_time + 1 + stalled));
    for m in in_time + 2 + stalled..in_time + 40 {
        hand.set(at(m));
        assert!(rendered(m));
    }
    assert_eq!(counted(&out), stalled - 3, "the thread's own count");
    let late = out.late();
    assert_eq!(late.chunks, stalled - 3, "{late:?}");
    let (took, behind) = (late.render.as_secs_f64(), late.behind.as_secs_f64());
    // (Kept in whole nanoseconds.)
    assert!((took - stalled as f64 * A_CHUNK).abs() < 1e-8, "{late:?}");
    assert!((behind - (stalled as f64 + 0.5) * A_CHUNK).abs() < 1e-8);
    assert_eq!(out.underruns(), 0, "no device ran short");
    drop(music);
}

/// Music that is owed and not rendered is late too. With the music thread
/// held in a deck's render, the count and the time behind grow as the
/// time passes, read from here without waiting, to exactly the chunks
/// past their deadline; once the deck lets go and the thread catches up,
/// the count has not moved: none was counted twice.
#[test]
fn with_no_device_chunks_owed_and_never_rendered_are_counted_late_each_once() {
    let hand = Hand::default();
    let out = Out::threaded_at(|_, _| None, hand.now());
    let (frames, entered) = (Arc::default(), Arc::new(AtomicBool::new(false)));
    let (open, gate) = std::sync::mpsc::channel();
    let music = out.music(Held {
        frames: Arc::clone(&frames),
        entered: Arc::clone(&entered),
        gate: Some(gate),
    });
    assert!(begun(&out));
    assert_eq!(out.late().chunks, 0);
    hand.set(at(1));
    assert!(until(|| entered.load(Ordering::SeqCst)), "the deck is held");
    let mut last = out.late();
    assert_eq!(last.chunks, 0, "{last:?}");
    // (Far enough behind that the thread catches up over several passes.)
    let most = 400;
    for m in 2..=most {
        hand.set(at(m));
        let late = out.late();
        assert_eq!(late.chunks, m.saturating_sub(4), "{m}: {late:?}");
        let behind = at(m) - A_CHUNK;
        assert!(
            (late.behind.as_secs_f64() - behind).abs() < 1e-8,
            "{late:?}"
        );
        assert!(late.behind > last.behind && late.chunks >= last.chunks);
        last = late;
    }
    assert_eq!(frames.load(Ordering::SeqCst), 0, "nothing was rendered");
    // Let go, the time standing still: the thread finishes those chunks,
    // and all the while the count is what it was.
    assert!(open.send(()).is_ok());
    let mut same = true;
    assert!(until(|| {
        same &= out.late().chunks == most - 4;
        frames.load(Ordering::SeqCst) >= most * CHUNK as u64
    }));
    assert!(same, "the count moved while the thread caught up");
    // In time again, nothing more is late.
    for m in most + 1..most + 40 {
        hand.set(at(m));
        assert!(until(|| frames.load(Ordering::SeqCst) >= m * CHUNK as u64));
        assert_eq!(out.late().chunks, most - 4);
    }
    let late = out.late();
    assert!(late.render.as_secs_f64() >= at(most) - at(1) - 1e-8);
    assert!((late.behind.as_secs_f64() - (at(most) - A_CHUNK)).abs() < 1e-8);
    assert_eq!(out.underruns(), 0);
    drop(music);
}

/// A device that comes back ends the silent clock: what that clock still
/// owed is counted then, once, whether or not it was read before, and
/// from there the device's own underruns are what is counted.
#[test]
fn when_the_device_comes_back_what_the_silence_still_owed_is_counted_once() {
    // Held until `at(30)`, when chunks 1 to 26 are late, read then or
    // not; and held until chunk `k` is exactly on its deadline, which with
    // those after it is not late: only the `k - 1` before it are.
    let (k, on) = (30, deadline(30));
    for (held_to, late, read_while_held) in
        [(at(30), 26, false), (at(30), 26, true), (on, k - 1, false)]
    {
        let (hand, remote) = (Hand::default(), Remote::default());
        let dev = remote.clone();
        let out = Out::threaded_at(
            move |source, begun| test_device::stream_told(&dev, SR as u32, source, begun),
            hand.now(),
        );
        let stale = || out.inner.stats.stale_ring.load(Ordering::Acquire);
        assert!(until(|| out.clock().rendering() >= CHUNK as u64 * 4));
        assert_eq!((out.late().chunks, next_due(&out)), (0, f64::INFINITY));
        // The device goes, and the silent clock begins, at 0.
        remote.refuse(true);
        remote.lose();
        assert!(until(|| out.state() == Some(State::Reopening)));
        assert!(until(|| stale() > 0) && begun(&out));
        let (frames, entered) = (Arc::default(), Arc::new(AtomicBool::new(false)));
        let (open, gate) = std::sync::mpsc::channel();
        let music = out.music(Held {
            frames: Arc::clone(&frames),
            entered: Arc::clone(&entered),
            gate: Some(gate),
        });
        // The thread is held in chunk 1 while the time passes.
        hand.set(at(1));
        assert!(until(|| entered.load(Ordering::SeqCst)));
        hand.set(held_to);
        if read_while_held {
            assert_eq!(out.late().chunks, late);
        }
        // The device is back before the thread runs again: chunk 1 is
        // finished late, and the rest are never rendered in silence.
        remote.refuse(false);
        assert!(until(|| out.state() == Some(State::Playing)));
        assert!(open.send(()).is_ok());
        assert!(until(|| next_due(&out) == f64::INFINITY));
        assert!(until(|| counted(&out) >= late));
        // Played on, the time moving, nothing more is late.
        for m in 1..30 {
            hand.set(held_to + m as f64 * A_CHUNK);
            remote.pull(CHUNK);
            assert_eq!((counted(&out), out.late().chunks), (late, late), "{m}");
        }
        drop(music);
    }
}

/// A manual output has no thread to wake and no time of its own: what it
/// counts is rendering that takes longer than the music it makes plays
/// for, by more than the slack. The accounting allocates nothing.
#[test]
fn a_manual_output_counts_the_chunks_its_rendering_made_late() {
    let out = Out::manual();
    assert_eq!(out.late(), Late::default());
    let mut buf = vec![0.0f32; CHUNK * 2];
    out.advance_into(&mut buf);
    let idle = out.late();
    assert_eq!((idle.chunks, idle.behind), (0, Duration::ZERO), "{idle:?}");
    let stall = Arc::new(AtomicBool::new(true));
    let stalled = SLACK + 2.0 * CHUNK as f64 / f64::from(SR);
    let music = out.music(Stalls {
        frames: Arc::default(),
        stall: Arc::clone(&stall),
        to: Arc::default(),
        secs: stalled,
        hand: None,
    });
    assert_no_alloc(|| out.advance_into(&mut buf));
    let late = out.late();
    assert!(late.chunks >= 1, "{late:?}");
    assert!(late.render.as_secs_f64() >= stalled - 1e-8, "{late:?}");
    assert!(late.behind > Duration::from_secs_f64(SLACK), "{late:?}");
    assert!(late.behind <= late.render && late.wake.is_zero());
    assert_eq!(out.underruns(), 0);
    drop(music);
}

#[test]
fn a_silent_output_plays_its_decks_to_nobody() {
    let out = Out::silent();
    assert!(!out.is_manual() && !out.audible());
    assert_eq!(
        (out.state(), out.heard(), out.latency()),
        (None, None, None)
    );
    assert!(!out.play(&Clip::new(vec![0.5; 8]), Hear::default()));
    assert!(!out.add(Tone::new(0.5)).sounding());

    let frames = Arc::new(AtomicU64::new(0));
    let music = out.music(Count(Arc::clone(&frames)));
    assert!(
        out.advance(4410).is_empty(),
        "its own thread keeps the time"
    );
    assert_eq!(music.lag(), None);
    assert!(
        until(|| { frames.load(Ordering::SeqCst) >= 2 * CHUNK as u64 }),
        "the deck is played"
    );
    assert_eq!(
        frames.load(Ordering::SeqCst) % CHUNK as u64,
        0,
        "a chunk at a time"
    );
    assert_eq!(out.underruns(), 0);

    // A dropped deck is taken off and ends, though the output lives on.
    drop(music);
    assert_eq!(out.decks(), 0);
    assert!(
        until(|| { frames.load(Ordering::SeqCst) == u64::MAX }),
        "the deck ends"
    );
}

#[test]
fn muted_the_processes_output_is_a_silent_one() {
    // Without GAMETA_MUTE this would open the real device.
    if std::env::var_os("GAMETA_MUTE").is_none() {
        return;
    }
    let out = Out::start();
    assert_eq!(out.state(), None);
    assert!(!out.is_manual() && !out.audible());
}

#[test]
fn when_the_last_handle_goes_the_callback_stops_and_lets_go_of_what_it_held() {
    let (out, remote) = rig();
    let tone = Tone::new(0.5);
    let dropped_on = Arc::clone(&tone.dropped_on);
    let sound = out.add(tone);
    let frames = Arc::new(AtomicU64::new(0));
    let music = out.music(Count(Arc::clone(&frames)));
    assert!(remote.pull(8).iter().all(|s| near(*s, 0.5)));

    let other = out.clone();
    drop(out);
    assert!(
        remote.pull(8).iter().all(|s| near(*s, 0.5)),
        "a clone keeps it"
    );
    drop(music);
    drop(other);
    assert!(
        until(|| remote.pull(8) == [0.0; 16]),
        "the device falls silent"
    );
    assert!(
        until(|| { frames.load(Ordering::SeqCst) == u64::MAX }),
        "the deck ends"
    );
    assert!(
        until(|| { dropped_on.lock().unwrap().is_some() }),
        "the synth is let go"
    );
    drop(sound);
}

// ---- what a game hands over cannot break the sound ----

/// A synth that glides toward its knob, as engines and wind do.
struct Glide {
    knob: Knob,
    level: f32,
}

impl Source for Glide {
    fn add(&mut self, out: &mut [f32]) {
        for s in out {
            self.level += (self.knob.get() - self.level) * 0.1;
            *s += self.level;
        }
    }
}

#[test]
fn a_knob_set_to_what_is_not_a_number_keeps_the_last_number_and_the_synth_sounds_on() {
    let knob = Knob::new(0.25);
    let mut b = bench();
    b.add(Glide {
        knob: knob.clone(),
        level: 0.0,
    });
    b.fill(64, 0.0);
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        knob.set(bad);
        assert_eq!(knob.get(), 0.25, "{bad} is not taken");
    }
    let out = b.fill(64, 0.0);
    assert!(out.iter().all(|s| near(*s, 0.25)), "{:?}", &out[..4]);
    knob.set(0.5);
    let out = b.fill(256, 0.0);
    assert!(
        near(out[510], 0.5),
        "it follows the next number: {}",
        out[510]
    );
}

/// The synth reads an event and leaves zero in one step: an event the game
/// adds right after a take is the next take's, never wiped by a reset that
/// comes after the read (as a `get` then `set(0.0)` would wipe it).
#[test]
fn an_event_added_around_a_take_is_taken_exactly_once() {
    let knob = Knob::new(0.0);
    knob.add(1.0);
    knob.add(0.5);
    let first = knob.take();
    knob.add(2.0); // lands just after the synth's take
    assert_eq!((first, knob.take(), knob.take()), (1.5, 2.0, 0.0));
    knob.add(f32::NAN);
    knob.add(f32::INFINITY);
    knob.add(-1.0);
    knob.add(0.0);
    assert_eq!(knob.take(), 0.0, "an event is a number above zero");
}

/// An impact (a speed) heard as the hardest since the synth last took it:
/// four steps of the same knock are that knock, not four times it.
#[test]
fn an_impact_raised_is_its_peak_since_the_last_take() {
    let knob = Knob::new(0.0);
    for _ in 0..4 {
        knob.raise(2.0);
    }
    assert_eq!(knob.take(), 2.0);
    for v in [1.0, 3.0, 2.5] {
        knob.raise(v);
    }
    assert_eq!(knob.take(), 3.0);
    knob.raise(f32::NAN);
    knob.raise(f32::INFINITY);
    knob.raise(-4.0);
    assert_eq!(knob.take(), 0.0, "an impact is a number above zero");
}

#[test]
fn a_sound_past_the_voices_takes_the_quietest_ones_place() {
    let soft = Clip::new(vec![0.001; 5000]);
    let loud = Clip::new(vec![0.1; 5000]);
    let mut b = bench();
    for i in 0..VOICES {
        let gain = if i == VOICES / 2 { 0.2 } else { 1.0 };
        b.play(
            &soft,
            Hear {
                gain,
                ..Hear::default()
            },
        );
    }
    b.fill(8, 0.0);
    b.play(&loud, Hear::default());
    let out = b.fill(8, 0.0);
    assert_eq!(b.voices(), VOICES);
    let want = 0.001 * (VOICES - 1) as f32 * std::f32::consts::FRAC_1_SQRT_2
        + 0.1 * std::f32::consts::FRAC_1_SQRT_2;
    assert!(out.iter().all(|s| near(*s, want)), "{} for {want}", out[0]);
    assert_eq!(b.empty_trash(), 1, "the quiet one is handed back");
}

/// The device's counts are read as one callback left them, stepped by
/// hand: a read while a callback is half way through writing them never
/// gives the half-written figure (main's could: a new `asked` with the old
/// `played` is a step back in time), and once it is done what is heard
/// has not gone back.
#[test]
fn what_is_heard_is_read_whole_and_never_goes_back() {
    let stats = Stats::new();
    stats.took(512, 0);
    stats.took(256, 0);
    let before = stats.heard().expect("nothing is being written");
    assert!((512.0..=768.0).contains(&before), "{before}");
    // A callback begins: its sequence is odd and it has told the time and
    // how much it took, but not yet that it played it.
    let seq = stats.seq.load(Ordering::Relaxed);
    stats.seq.store(seq + 1, Ordering::Relaxed);
    stats.called.store(stats.nanos(), Ordering::Relaxed);
    stats.asked.store(300, Ordering::Relaxed);
    assert_eq!(stats.heard(), None, "the half-written counts are not read");
    stats.played.fetch_add(300, Ordering::Relaxed);
    stats.seq.store(seq + 2, Ordering::Release);
    let after = stats.heard().expect("the callback is done");
    assert!(after >= before, "heard went back from {before} to {after}");
    assert!((768.0..=1068.0).contains(&after), "{after}");
}

// ---- a manual output is the device's mix ----

/// The same deck, effect, synth and volumes, played once through the
/// stand-in device's callback and once through a manual output, give the
/// same samples: an offline render is what the device would have played.
#[test]
fn a_manual_output_gives_what_the_device_is_given() {
    let clip = Clip::render(0.05, |t| (t * 2000.0).sin() * 0.6);
    let hear = Hear {
        gain: 0.8,
        pan: -0.4,
        pitch: 1.5,
        delay: 0.003,
    };
    let (device, remote) = rig();
    device.volume(0.7);
    device.music_volume(0.5);
    let manual = Out::manual();
    manual.volume(0.7);
    manual.music_volume(0.5);
    // The device has played the ring's first lead of silence before a deck
    // comes in (`playing`): the manual output plays as much silence first,
    // so both volumes have glided as far.
    assert!(
        until(|| device.inner.stats.primed.load(Ordering::Relaxed)
            && device.clock().rendering() == (LEAD - CHUNK) as u64),
        "the ring is full of silence"
    );
    let deck = device.music(Ramp(0));
    assert!(remote.pull(LEAD).iter().all(|s| *s == 0.0));
    assert_eq!(manual.advance(LEAD).len(), LEAD * 2);
    let _deck = manual.music(Ramp(0));
    assert!(device.play(&clip, hear) && manual.play(&clip, hear));
    let (_a, _b) = (device.add(Tone::new(0.1)), manual.add(Tone::new(0.1)));
    for frames in [300, 1, 777, 256, 1500] {
        ahead(&device, &deck, frames);
        let (heard, made) = (remote.pull(frames), manual.advance(frames));
        assert_eq!(heard, made, "{frames} frames");
    }
    assert_eq!(device.underruns(), 0);
}

#[test]
fn soften_handles_below_above_knee_nan_and_single_pass() {
    let mut xs = [
        -0.5,
        0.0,
        0.5,
        1.5,
        -2.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ];
    soften(&mut xs);
    assert_eq!(xs[0], -0.5);
    assert_eq!(xs[1], 0.0);
    assert_eq!(xs[2], 0.5);
    assert!(near(xs[3], soft(1.5)) && xs[3] < 1.0 && xs[3] > 0.7);
    assert!(near(xs[4], soft(-2.0)) && xs[4] > -1.0 && xs[4] < -0.7);
    assert_eq!(xs[5], 0.0);
    assert_eq!(xs[6], 1.0);
    assert_eq!(xs[7], -1.0);
    // Distinguishes zero, one, and two passes above the knee.
    let once = xs[3];
    let mut twice = [once];
    soften(&mut twice);
    assert!(1.5 > once && once > twice[0], "0/1/2 passes distinct");
}

#[test]
fn silent_and_reopened_out_keeps_monotonic_clock_and_bounded_lag() {
    // 1. Silent output advances both Clock::rendering() and Clock::now().
    let hand = Hand::default();
    let silent = Out::threaded_at(|_, _| None, hand.now());
    let frames = Arc::new(AtomicU64::new(0));
    let _m = silent.music(Count(Arc::clone(&frames)));
    assert!(begun(&silent));
    hand.set(1.0);
    let one_sec = (1.0 * f64::from(SR)) as u64 / CHUNK as u64 * CHUNK as u64;
    assert!(until(|| frames.load(Ordering::SeqCst) >= one_sec));
    assert!(silent.clock().rendering() >= one_sec - CHUNK as u64);
    assert!(silent.clock().now() >= one_sec);

    // 2. Device loss with a nonempty ring -> silent progress -> reopen ->
    //    monotonic Clock::now(), zero stale audio, bounded Music::lag().
    let hand = Hand::default();
    let remote = Remote::default();
    let dev = remote.clone();
    let out = Out::threaded_at(
        move |source, begun| test_device::stream_told(&dev, SR as u32, source, begun),
        hand.now(),
    );
    let deck = out.music(Ramp(0));
    // Fill ring and pull one buffer so ring is nonempty before device loss.
    assert!(until(|| out.clock().rendering() >= CHUNK as u64 * 4));
    let _ = remote.pull(CHUNK);
    let before_loss = out.clock().now();
    // Lose device and advance silent time by 1 second.
    remote.refuse(true);
    remote.lose();
    assert!(until(|| out.state() == Some(State::Reopening)));
    // (The music thread looks at the time while the device plays too: it
    // has begun its silent clock once it has said what the ring held.)
    let stale = || out.inner.stats.stale_ring.load(Ordering::Acquire);
    assert!(until(|| stale() > 0) && begun(&out));
    // While Reopening, add() still queues sources (state, not one-shot clips).
    let reopened_src = out.add(Tone::new(0.0));
    assert!(reopened_src.sounding(), "Reopening accepts sources");
    hand.set(1.0);
    assert!(until(|| out.clock().now() >= before_loss + one_sec));
    let after_silence = out.clock().now();
    // Reopen device and pull fresh buffers.
    remote.refuse(false);
    assert!(until(|| out.state() == Some(State::Playing)));
    for _ in 0..8 {
        let _ = remote.pull(CHUNK);
        assert!(
            out.clock().now() >= after_silence,
            "Clock::now moved backwards on reopen: {} < {after_silence}",
            out.clock().now()
        );
    }
    // Lag after resuming must reflect only the ring lead, not the 1s outage.
    assert!(until(|| deck.lag().is_some_and(|l| l < 0.25)));
    let lag = deck.lag().unwrap();
    assert!(lag < 0.25, "lag included silent outage: {lag} s");

    // 2b. Short outage (`due == 0`, zero silent chunks rendered) with a
    //     nonempty ring still keeps Clock::now() aligned with rendered frames
    //     and Music::lag() bounded after stale-ring discard.
    let before_short = out.clock().now();
    let stale_before = stale();
    remote.refuse(true);
    remote.lose();
    assert!(until(|| out.state() == Some(State::Reopening)));
    assert!(until(
        || stale() > stale_before && next_due(&out).is_finite()
    ));
    // Reopen immediately without advancing `hand` (so `due == 0`).
    remote.refuse(false);
    assert!(until(|| out.state() == Some(State::Playing)));
    for _ in 0..6 {
        let _ = remote.pull(CHUNK);
        assert!(
            out.clock().now() >= before_short,
            "Clock::now moved backwards on short reopen: {} < {before_short}",
            out.clock().now()
        );
    }
    let short_lag = deck.lag().unwrap();
    assert!(
        short_lag < 0.25,
        "short reopen left stale lag behind: {short_lag} s"
    );

    // 3. Terminal State::Failed refuses add_as.
    remote.refuse(true);
    remote.lose();
    assert!(until(|| out.state() == Some(State::Failed)));
    assert!(
        !out.add(Tone::new(0.1)).sounding(),
        "Failed refuses sources"
    );
    drop(reopened_src);
    drop(deck);
}
