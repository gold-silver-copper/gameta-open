//! Per-part scopes: a node put on each part's sound in the live song (after
//! its level) that passes the sound through as it is, and writes what it
//! heard into [`METERS`]: the loudest sample since the window last looked,
//! and the last [`WAVE`] points of its waveform (one in [`EVERY`] samples,
//! left and right together). It writes atomics only: no lock, no
//! allocation. An export renders no scopes (they are put on the live song
//! alone), so the meters show what is playing. [`MASTER`] is the same for
//! the whole mix, written by the producer as it fills the ring.

use compose::pattern::lower::LEVELS;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use synth::song::{Activity, Node, Run, Shape};

/// Points of waveform a scope keeps, and the samples a point stands for.
pub const WAVE: usize = 256;
pub const EVERY: usize = 8;

/// What a part's scope heard.
pub struct Meter {
    peak: AtomicU32,
    wave: [AtomicU32; WAVE],
    at: AtomicUsize,
}

impl Meter {
    const fn new() -> Meter {
        Meter {
            peak: AtomicU32::new(0),
            wave: [const { AtomicU32::new(0) }; WAVE],
            at: AtomicUsize::new(0),
        }
    }

    /// A stretch of sound heard (left and right, frame by frame): a point
    /// of its waveform for one frame in [`EVERY`], and its loudest sample
    /// kept. Atomics only: no lock, no allocation.
    pub fn hear(&self, frames: impl Iterator<Item = [f32; 2]>) {
        let mut at = self.at.load(Ordering::Relaxed);
        let mut peak = 0.0f32;
        for (k, [l, r]) in frames.enumerate() {
            for x in [l, r] {
                if x.is_finite() {
                    peak = peak.max(x.abs());
                }
            }
            if k % EVERY == 0 {
                if let Some(w) = self.wave.get(at % WAVE) {
                    w.store((0.5 * (l + r)).to_bits(), Ordering::Relaxed);
                }
                at = at.wrapping_add(1);
            }
        }
        self.at.store(at, Ordering::Release);
        self.peak.fetch_max(peak.to_bits(), Ordering::Relaxed);
    }

    /// The loudest sample since this was last asked (0..1 and over).
    pub fn take_peak(&self) -> f32 {
        f32::from_bits(self.peak.swap(0, Ordering::Relaxed))
    }

    /// The last [`WAVE`] points, oldest first.
    pub fn wave(&self) -> [f32; WAVE] {
        let at = self.at.load(Ordering::Acquire);
        std::array::from_fn(|k| {
            let i = (at + k) % WAVE;
            self.wave
                .get(i)
                .map_or(0.0, |w| f32::from_bits(w.load(Ordering::Relaxed)))
        })
    }
}

/// A meter for each part that has a live level (the part at its place in
/// the song).
pub static METERS: [Meter; LEVELS] = [const { Meter::new() }; LEVELS];

/// What the whole mix sounds like as it leaves for the sound card (after
/// the volume, the pause fade and a seek's dip): written by the producer.
pub static MASTER: Meter = Meter::new();

/// The scope on the part at `slot`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scope {
    pub slot: u16,
}

synth::song::kind!(Scope {
    hit: (),
    ports: {},
    shape: |_| stereo_through(),
    make: |k, _| Scoping {
        slot: usize::from(k.slot)
    },
    playable: |_| false,
});

/// A scope's shape: a stereo pair in, the same pair out, an effect.
fn stereo_through() -> Shape {
    let mut shape = Shape::default();
    (shape.audio_in, shape.audio_out) = (2, 2);
    shape.class = synth::song::Class::Effect;
    shape
}

struct Scoping {
    slot: usize,
}

impl Node for Scoping {
    fn reset(&mut self) {}

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let (l, r) = (cx.input(0), cx.input(1));
        for (c, input) in [l, r].into_iter().enumerate() {
            for (o, x) in cx.output(c).iter_mut().zip(input) {
                *o = *x;
            }
        }
        if let Some(m) = METERS.get(self.slot) {
            m.hear(l.iter().zip(r).map(|(a, b)| [*a, *b]));
        }
        Activity::Advance
    }
}

/// What the live song puts on part `k`'s sound: its scope (a part past the
/// meters goes on as it is).
pub fn tap(
    s: &mut synth::song::SongBuilder,
    sound: synth::song::Pair,
    k: usize,
) -> synth::song::Pair {
    match u16::try_from(k).ok().filter(|_| k < LEVELS) {
        Some(slot) => {
            let node = s.add(Scope { slot });
            s.chain(sound, node)
        }
        None => sound,
    }
}
