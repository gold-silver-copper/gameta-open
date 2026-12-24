//! The music thread's end: the engine that plays the songs, pulled a frame
//! at a time at the speed the game's time asks, and what the game says of
//! the mix done to it on the way out. It never locks, allocates or frees:
//! what it is told and what it tells are numbers ([`Shared`]).

use crate::pattern::lower::LEVELS;
use dsp::Part;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use synth::mixer::{LiveWord, Q, Render};
use synth::play::time::Clock;

/// No frame: no song is waiting to land.
pub(crate) const NEVER: u64 = u64::MAX;

/// The most a level word moves in a quantum: all the way in 46 ms.
const STEP: f32 = 1.0 / 32.0;

fn bits(v: f32) -> AtomicU32 {
    AtomicU32::new(v.to_bits())
}

fn get(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Ordering::Relaxed))
}

/// Where the deck is: at clock frame `clock` its output is at engine frame
/// `pos`, moving `rate` engine frames a clock frame; `pulled` engine frames
/// are rendered.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Place {
    pub clock: u64,
    pub pos: f64,
    pub rate: f32,
    pub pulled: u64,
}

impl Place {
    /// The engine frame heard at clock frame `clock`.
    pub fn at(&self, clock: f64) -> f64 {
        self.pos + (clock - self.clock as f64) * f64::from(self.rate)
    }

    /// The clock frame engine frame `frame` is heard on (the deck stopped:
    /// as if it ran).
    pub fn clock_of(&self, frame: f64) -> f64 {
        let rate = if self.rate > 0.01 { self.rate } else { 1.0 };
        self.clock as f64 + (frame - self.pos) / f64::from(rate)
    }
}

/// What the game's thread and the music thread tell each other.
pub(crate) struct Shared {
    /// Odd while [`Place`] is being written.
    seq: AtomicU64,
    clock: AtomicU64,
    pos: AtomicU64,
    pulled: AtomicU64,
    rate: AtomicU32,
    /// The speed the game asks for.
    pub want_rate: AtomicU32,
    /// Each song's level words' targets: a song has one bank, the next the
    /// other, and the deck goes over to the other on the line.
    pub banks: [[AtomicU32; LEVELS]; 2],
    /// The engine frame the next song lands on ([`NEVER`]: none waits),
    /// and the frames before it the song playing is let go over.
    pub line: AtomicU64,
    pub fade: AtomicU64,
    /// The gain the intensity gives the whole mix, and how much of the room
    /// the place lets in.
    pub hard: AtomicU32,
    pub wet: AtomicU32,
    pub playing: AtomicBool,
    /// The loudest sample lately.
    pub peak: AtomicU32,
}

impl Shared {
    pub fn new() -> Shared {
        Shared {
            seq: AtomicU64::new(0),
            clock: AtomicU64::new(0),
            pos: AtomicU64::new(0f64.to_bits()),
            pulled: AtomicU64::new(0),
            rate: bits(1.0),
            want_rate: bits(1.0),
            banks: Default::default(),
            line: AtomicU64::new(NEVER),
            fade: AtomicU64::new(1),
            hard: bits(1.0),
            wet: bits(0.0),
            playing: AtomicBool::new(true),
            peak: bits(0.0),
        }
    }

    /// Where the deck is, as it last said (whole: never half of one place
    /// and half of the next).
    pub fn place(&self) -> Place {
        let mut place = Place::default();
        for _ in 0..8 {
            let before = self.seq.load(Ordering::Acquire);
            place = Place {
                clock: self.clock.load(Ordering::Acquire),
                pos: f64::from_bits(self.pos.load(Ordering::Acquire)),
                rate: f32::from_bits(self.rate.load(Ordering::Acquire)),
                pulled: self.pulled.load(Ordering::Acquire),
            };
            if before.is_multiple_of(2) && self.seq.load(Ordering::Acquire) == before {
                break;
            }
            std::hint::spin_loop();
        }
        place
    }

    fn tell(&self, place: Place) {
        self.seq.fetch_add(1, Ordering::AcqRel);
        self.clock.store(place.clock, Ordering::Release);
        self.pos.store(place.pos.to_bits(), Ordering::Release);
        self.rate.store(place.rate.to_bits(), Ordering::Release);
        self.pulled.store(place.pulled, Ordering::Release);
        self.seq.fetch_add(1, Ordering::AcqRel);
    }

    pub fn set(&self, bank: usize, word: usize, v: f32) {
        if let Some(a) = self.banks.get(bank).and_then(|b| b.get(word)) {
            a.store(v.to_bits(), Ordering::Relaxed);
        }
    }
}

/// The music thread's deck.
pub(crate) struct Deck {
    render: Render,
    words: Arc<[LiveWord]>,
    shared: Arc<Shared>,
    clock: Clock,
    /// Engine frames rendered, and the last four of them, a side each.
    pulled: u64,
    left: [f32; 4],
    right: [f32; 4],
    /// How far the output is past the second of the four.
    frac: f64,
    rate: f32,
    /// The bank the song playing has, and whether the deck has gone over
    /// to it for the line not yet reached.
    bank: usize,
    over: bool,
    /// The line being let go to, and its gain now.
    line: u64,
    let_go: f32,
    hard: f32,
    wet: f32,
    room: dsp::Reverb,
    peak: f32,
}

impl Deck {
    pub fn new(render: Render, words: Arc<[LiveWord]>, shared: Arc<Shared>, clock: Clock) -> Deck {
        Deck {
            render,
            words,
            shared,
            clock,
            pulled: 0,
            left: [0.0; 4],
            right: [0.0; 4],
            frac: 0.0,
            rate: 1.0,
            bank: 0,
            over: false,
            line: NEVER,
            let_go: 1.0,
            hard: 1.0,
            wet: 0.0,
            room: dsp::Reverb::new(synth::play::SR),
            peak: 0.0,
        }
    }

    /// Once an engine quantum: the line is looked for, the level words go
    /// toward their targets (onto them, where the next song takes them
    /// over), and the speed toward the game's.
    fn quantum(&mut self) {
        self.line = self.shared.line.load(Ordering::Acquire);
        let crossing = self.line != NEVER && !self.over && self.pulled + Q as u64 > self.line;
        if crossing {
            self.bank ^= 1;
            self.over = true;
        }
        let targets = self.shared.banks.get(self.bank);
        for (word, target) in self.words.iter().zip(targets.into_iter().flatten()) {
            let (now, to) = (word.get(), get(target));
            let next = if crossing {
                to
            } else {
                now + (to - now).clamp(-STEP, STEP)
            };
            word.set(next);
        }
        let want = get(&self.shared.want_rate);
        if want.is_finite() {
            self.rate += (want.clamp(0.5, 2.0) - self.rate) * 0.05;
        }
    }

    /// The engine's next frame, at the gain the line gives it.
    fn pull(&mut self) {
        if self.pulled.is_multiple_of(Q as u64) {
            self.quantum();
        }
        let mut frame = [0.0f32; 2];
        self.render.pull(&mut frame, 2);
        if self.line != NEVER {
            if self.pulled >= self.line {
                // The next song is here, whole.
                self.let_go = 1.0;
                self.over = false;
                self.line = NEVER;
                self.shared.line.store(NEVER, Ordering::Release);
            } else {
                let fade = self.shared.fade.load(Ordering::Relaxed).max(1);
                let left = ((self.line - self.pulled) as f32 / fade as f32).min(1.0);
                self.let_go = left * left;
            }
        }
        self.pulled += 1;
        let [l, r] = frame;
        self.left = [self.left[1], self.left[2], self.left[3], l * self.let_go];
        self.right = [self.right[1], self.right[2], self.right[3], r * self.let_go];
    }

    fn place(&self, running: bool) -> Place {
        Place {
            clock: self.clock.rendering(),
            pos: self.pulled as f64 - 3.0 + self.frac,
            rate: if running { self.rate } else { 0.0 },
            pulled: self.pulled,
        }
    }
}

impl synth::play::Render for Deck {
    fn render(&mut self, out: &mut [f32]) {
        let running = self.shared.playing.load(Ordering::Relaxed);
        self.shared.tell(self.place(running));
        if !running {
            out.fill(0.0);
            self.shared.peak.store(0f32.to_bits(), Ordering::Relaxed);
            return;
        }
        let (hard, wet) = (get(&self.shared.hard), get(&self.shared.wet));
        for frame in out.as_chunks_mut::<2>().0 {
            self.frac += f64::from(self.rate);
            while self.frac >= 1.0 {
                self.frac -= 1.0;
                self.pull();
            }
            let at = 1.0 + self.frac;
            let dry = [
                dsp::read::cubic(&self.left, at),
                dsp::read::cubic(&self.right, at),
            ];
            self.hard += (hard - self.hard) * 0.001;
            self.wet += (wet - self.wet) * 0.001;
            let room = self.room.run(dry);
            for ((s, d), w) in frame.iter_mut().zip(dry).zip(room) {
                let x = (d + w * self.wet) * self.hard;
                *s = if x.is_finite() { x } else { 0.0 };
                self.peak = self.peak.max(s.abs());
            }
        }
        self.shared
            .peak
            .store(self.peak.to_bits(), Ordering::Relaxed);
        // (The level falls away over a fifth of a second.)
        self.peak *= 0.97;
    }
}
