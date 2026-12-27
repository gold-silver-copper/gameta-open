//! The band's instruments, put together from `audio/dsp`: doubled
//! distorted guitars (dsp's guitar chain), a lead guitar, basses, kits
//! (dsp's kick, two-headed drums and plates, or a drum machine's circuits,
//! plus a clap and timpani of its own), harpsichord, a Rhodes and a music
//! box (dsp's struck tines and teeth), synth leads and plucks, and cloud
//! pads (dsp's pad). Each is made once and allocates nothing while it
//! plays.

use dsp::Part as _;
use dsp::{
    AdaaTanh, Biquad, Clap808, Clap909, Compressor, Cowbell808, Cymbal808, Drum, DrumTone, Hat808,
    Hat909, Kick808, Kick909, KsString, Ladder, Metal, MetalTone, Osc, Ride909, Smoother, Snare808,
    Snare909, Supersaw as DspSupersaw, Svf, Tom808, Tom909, Unison, Wave, White, equal_power, hz,
    soft,
};

use dsp::{Ring, SR};

/// A note's exponential fall: `exp(-t * rate)`.
fn fall(t: f32, rate: f32) -> f32 {
    (-t * rate).exp()
}

/// Seconds for `exp(-t * rate)` to fall 60 dB.
fn sixty(rate: f32) -> f32 {
    6.91 / rate
}

// ---------------------------------------------------------------- guitar

/// The strings of the guitars' power chord on `root` (MIDI), each its note,
/// how hard and the seconds it rings: palm-muted (`mute`) or left ringing;
/// with `pinch` the octave string squeals two octaves and a fifth above
/// the root instead.
pub fn chord(
    root: f32,
    fifth: bool,
    mute: bool,
    vel: f32,
    pinch: bool,
) -> [Option<(f32, f32, f32)>; 3] {
    let seconds = if mute { 0.1 } else { 3.5 };
    let vel = 0.5 + 0.5 * vel;
    let top = root + if pinch { 31.0 } else { 12.0 };
    let fifth = fifth.then_some(root + 7.0);
    [Some(root), fifth, Some(top)].map(|n| n.map(|n| (n, vel, seconds)))
}

/// The strings of a tremolo-picked `note` with its octave and `harmony` (a
/// fifth when `None`), as [`chord`] gives a chord's.
pub fn pick(note: f32, vel: f32, harmony: Option<f32>) -> [(f32, f32, f32); 3] {
    let vel = 0.35 + 0.4 * vel;
    [note, harmony.unwrap_or(note + 7.0), note + 12.0].map(|n| (n, vel, 0.5))
}

// ---------------------------------------------------------------- bass

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BassKind {
    /// A picked bass doubling the guitars.
    Picked,
    /// Drifting detuned saws through a driven ladder, wide above and one
    /// below, over a sine, held.
    Reese,
}

/// How a picked bass is recorded under heavy guitars: its string as a
/// pickup hears it, split in two. What is under [`BASS_LOW`] Hz is kept
/// clean and pressed hard ([`BASS_PRESS`] to 1 over a level a soft
/// stroke reaches), so a note is as loud at its end as at its start for
/// as long as the hand holds it: the weight under the band. What is over
/// [`BASS_GRIT`] Hz is driven and rounded off above [`BASS_TOP`] Hz: the
/// pick and the growl that say which note it is. Between the two little
/// is left, which is where the guitars' own low end sits. (The two-band
/// bass of modern metal: a clean, limited low band and a distorted upper
/// one, as a Darkglass pedal's blend or Neural DSP's Parallax split it.)
const BASS_LOW: f32 = 180.0;
const BASS_GRIT: f32 = 450.0;
const BASS_TOP: f32 = 2800.0;
const BASS_PRESS: f32 = 8.0;
/// Seconds a bass string rings while its note is held, and once the
/// hands stop it (to -60 dB).
const BASS_RING: f32 = 2.5;
const BASS_STOP: f32 = 0.05;

/// The reese's saws: three, drifting, a sixth of a semitone apart from
/// the outermost to the outermost (as the two of a classic reese are), the side 3 dB under the middle; under 150 Hz they
/// are one ([`Unison`]), so they fold down to mono beating whole.
fn reese(rate: f32, seed: u32) -> Unison {
    let mut saws = Unison::new(rate, Wave::Saw, 3, seed);
    saws.detune = 8.0;
    saws.width = 0.7;
    saws.drift_cents = 1.5;
    saws
}

/// The reese's ladders' resonance, how hard their output is driven
/// into its tanh, and the samples between two moves of their cutoff.
const REESE_RES: f32 = 0.25;
const REESE_DRIVE: f32 = 2.2;
const REESE_STRIDE: u32 = 16;

pub struct Bass {
    rate: f32,
    kind: BassKind,
    string: KsString,
    /// The picked bass's two bands: the low one and what presses it, the
    /// upper one before its drive and after.
    low: Svf,
    press: Compressor,
    grit: Svf,
    drive: Svf,
    /// The reese's sine under it, its saws, its two ladders and their
    /// drive.
    sine: Osc,
    saws: Unison,
    ladders: [Ladder; 2],
    drives: [AdaaTanh; 2],
    /// What the drive left of a side under 150 Hz, taken out again.
    under: [Biquad; 2],
    freq: Smoother,
    note: f32,
    base: f32,
    bend_to: f32,
    bend_step: f32,
    bend_left: u32,
    age: u32,
    amp: Smoother,
    target: f32,
    /// How hard it was last struck.
    struck: f32,
    pub level: f32,
}

impl Bass {
    pub fn new(rate: f32, kind: BassKind, seed: u32) -> Bass {
        let rate = dsp::rate(rate);
        Bass {
            rate,
            kind,
            string: KsString::new(rate, 25.0, 41.0, BASS_RING, 0.35, seed),
            low: Svf::new(rate, BASS_LOW, 0.7),
            press: {
                let mut c = Compressor::new(rate);
                c.set(&[-26.02, BASS_PRESS, 0.004, 0.15, 0.0, 0.0]);
                c
            },
            grit: Svf::new(rate, BASS_GRIT, 0.7),
            drive: Svf::new(rate, BASS_TOP, 0.7),
            sine: Osc::new(rate, Wave::Sine),
            saws: reese(rate, seed),
            ladders: [Ladder::new(rate, 1200.0, REESE_RES); 2],
            drives: [AdaaTanh::default(); 2],
            under: [0.54, 1.31].map(|q| Biquad::highpass(rate, 150.0, q)),
            freq: Smoother::new(rate, 0.012, 55.0),
            note: 33.0,
            base: 33.0,
            bend_to: 33.0,
            bend_step: 0.0,
            bend_left: 0,
            age: 0,
            amp: Smoother::new(rate, 0.02, 0.0),
            target: 0.0,
            struck: 0.0,
            level: 0.4,
        }
    }

    /// A note (MIDI) at `vel`. A picked bass's string rings for as long
    /// as the note is held, however short it is written: a short note is
    /// one the hand stops early ([`Bass::release`]), not a string that
    /// dies by itself.
    pub fn note(&mut self, midi: f32, vel: f32) {
        // (A note that is not a number would stay in the smoothers and
        // silence every note after it.)
        if !midi.is_finite() {
            return;
        }
        let midi = midi.clamp(0.0, 127.0);
        let vel = if vel.is_finite() {
            vel.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.note = midi;
        self.base = midi;
        self.bend_to = midi;
        self.bend_step = 0.0;
        self.bend_left = 0;
        self.age = 0;
        (self.target, self.struck) = (vel, vel);
        if self.kind == BassKind::Picked {
            self.string.tune(hz(midi), BASS_RING);
            self.string.pulse(0.5 + 0.5 * vel, 0.2, 0.6);
        }
    }

    /// The note just struck, as it is `age` samples in (a note entered
    /// late): sounding at its level, its contour that far on. (A picked
    /// string is struck from its start; a note struck afresh, at age 0,
    /// rises through its smoother.)
    pub fn enter(&mut self, age: u64) {
        if self.kind != BassKind::Picked && age > 0 {
            self.age = u32::try_from(age).unwrap_or(u32::MAX);
            self.amp.set(self.target);
        }
    }

    /// Which bass it is.
    pub fn kind(&self) -> BassKind {
        self.kind
    }

    /// Slews the sounding note's pitch to `to` semitones from where it
    /// was struck (0: back there) over `frames` samples, without
    /// restarting the note or its attack transient (a picked string is
    /// retuned as it rings, a finger pushing it). A bend that is no number
    /// is ignored and returns `false`.
    pub fn bend(&mut self, to: f32, frames: u64) -> bool {
        if !to.is_finite() {
            return false;
        }
        let base = if self.base.is_finite() {
            self.base
        } else {
            33.0
        };
        let cur = if self.note.is_finite() {
            self.note
        } else {
            base
        };
        let target = (base + to.clamp(-24.0, 24.0)).clamp(0.0, 127.0);
        let over = u32::try_from(frames).unwrap_or(u32::MAX).max(1);
        self.note = cur;
        self.bend_to = target;
        self.bend_step = (target - cur) / over as f32;
        self.bend_left = over;
        true
    }

    /// Held on: a note let go where the next is joined to it does not fade,
    /// and is as loud as it was struck.
    pub fn hold(&mut self) {
        self.target = self.struck;
    }

    /// Lets go: held basses fade, a picked one is stopped by the hand.
    pub fn release(&mut self) {
        self.target = 0.0;
        self.bend_left = 0;
        if self.kind == BassKind::Picked {
            self.string.tune(hz(self.note), BASS_STOP);
        }
    }

    /// One stereo sample: the picked in the middle, the reese wide above
    /// 150 Hz.
    pub fn run(&mut self) -> (f32, f32) {
        let t = self.age as f32 / self.rate;
        let stride = self.age.is_multiple_of(REESE_STRIDE);
        self.age = self.age.saturating_add(1);
        if self.bend_left > 0 {
            self.bend_left -= 1;
            if self.bend_left == 0 {
                self.note = self.bend_to;
            } else {
                self.note += self.bend_step;
            }
            if self.kind == BassKind::Picked {
                self.string.retune(hz(self.note));
            }
        }
        let f = hz(self.note);
        let y = match self.kind {
            BassKind::Picked => {
                let x = self.string.run(0.0);
                let low = self.low.outputs(x).low;
                let [low, _] = self.press.run([low, low]);
                let grit = soft(self.grit.outputs(x).high * 6.0);
                soft(low * 8.0) * 0.3 + self.drive.outputs(grit).low * 0.08
            }
            BassKind::Reese => {
                let a = self.amp.next(self.target);
                let fq = self.freq.next(f);
                if stride {
                    let wob = 1600.0 + 1000.0 * (t * 1.7).sin();
                    for l in &mut self.ladders {
                        l.track(&[wob, REESE_RES]);
                    }
                }
                let (l, r) = self.saws.next(fq);
                let [ll, lr] = &mut self.ladders;
                let [gl, gr] = &mut self.drives;
                let sub = self.sine.next(fq) * 0.48;
                let side = |x: f32, ladder: &mut Ladder, drive: &mut AdaaTanh| {
                    drive.run(ladder.run(x * 0.6) * REESE_DRIVE) * 0.5 / REESE_DRIVE.tanh()
                };
                let (l, r) = (side(l, ll, gl), side(r, lr, gr));
                let mid = 0.5 * (l + r) + sub;
                let wide = self.under.iter_mut().fold(0.5 * (l - r), |x, f| f.run(x));
                let gain = a * finite(self.level);
                return ((mid + wide) * gain, (mid - wide) * gain);
            }
        };
        let level = finite(self.level);
        (y * level, y * level)
    }
}

/// `x` if it is a number, else 0.
fn finite(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

// ---------------------------------------------------------------- drums

/// The pitches the three toms' words and the kettle drum's are tuned from.
pub const TOMS: [f32; 3] = [165.0, 120.0, 85.0];
pub const KETTLE: f32 = 65.41;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Kick,
    Snare,
    Ghost,
    Clap,
    Hat,
    OpenHat,
    Ride,
    Crash,
    China,
    Cowbell,
    Agogo,
    Tom(f32),
    Timpani(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HandKind {
    Clap,
    Timpani,
}

/// A clap or a timpani stroke: what dsp's acoustic heads do not model.
#[derive(Clone, Copy, Debug)]
struct Hand {
    rate: f32,
    on: bool,
    kind: HandKind,
    pan: f32,
    age: u32,
    len: u32,
    vel: f32,
    /// Its stroke's own level (a factor: a piece's trim, not how hard).
    gain: f32,
    freq: f32,
    fade: f32,
    fade_step: f32,
    body: [Osc; 2],
    band: Svf,
    noise: White,
    /// Clap flam times (s): `[0.0, 0.011, 0.022]` plain.
    burst_offsets: [f32; 3],
    /// Clap burst decay (90.0 plain) or timpani mallet noise decay (60.0 plain).
    burst_decay: f32,
    /// Clap tail decay (9.0 plain) or timpani fundamental decay (1.6 plain).
    tail_decay: f32,
    /// Clap tail level (0.4 plain) or timpani mallet noise level (0.3 plain).
    tail_level: f32,
    /// Clap cupped low-pass blend (0.0 plain) or timpani pitch-bend depth (0.05 plain).
    low_mix: f32,
    /// Clap crisp high-pass blend (0.0 plain) or timpani fifth-overtone decay (2.5 plain).
    high_mix: f32,
    /// Clap output scale (1.4 plain) or timpani fifth-overtone level (0.4 plain).
    overtone_level: f32,
    /// Timpani fifth-overtone frequency ratio (1.504 plain).
    overtone_ratio: f32,
}

impl Hand {
    fn choke(&mut self) {
        if self.on {
            self.fade_step = self.fade_step.max(1.0 / (0.015 * self.rate));
        }
    }

    fn run(&mut self) -> f32 {
        let gain = self.fade;
        if self.fade_step > 0.0 {
            self.fade = (self.fade - self.fade_step).max(0.0);
            if self.fade <= 0.0 {
                self.on = false;
            }
        }
        let t = self.age as f32 / self.rate;
        self.age += 1;
        if self.age >= self.len {
            self.on = false;
        }
        let n = self.noise.sample();
        let y = match self.kind {
            HandKind::Timpani => {
                let f = self.freq * (1.0 + self.low_mix * fall(t, 10.0));
                let [a, b] = &mut self.body;
                (a.next(f) * fall(t, self.tail_decay)
                    + b.next(f * self.overtone_ratio)
                        * fall(t, self.high_mix)
                        * self.overtone_level
                    + self.band.outputs(n).band * fall(t, self.burst_decay) * self.tail_level)
                    * self.vel
            }
            HandKind::Clap => {
                let bursts = self
                    .burst_offsets
                    .iter()
                    .map(|s| {
                        if t >= *s {
                            fall(t - s, self.burst_decay)
                        } else {
                            0.0
                        }
                    })
                    .sum::<f32>()
                    + fall(t, self.tail_decay) * self.tail_level;
                let s = self.band.outputs(n);
                let tone = if self.low_mix == 0.0 && self.high_mix == 0.0 {
                    s.band
                } else {
                    s.band + self.low_mix * s.low + self.high_mix * s.high
                };
                tone * bursts * self.vel * self.overtone_level
            }
        };
        y * gain
    }
}

/// Per-stroke expressive articulation (player's stick/beater & damping controls).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Articulation {
    /// Strike place (`< 0` = kit's own sweet spot; `0..1` = center/bell to rim/edge).
    pub place: f32,
    /// Head/plate muffling (`0` = free, `1` = heavily damped).
    pub damp: f32,
    /// Stick or beater hardness (`-1` = soft felt, `0` = wood, `+1` = hard/nylon).
    pub bright: f32,
    /// Ring length multiplier (`0.25..2.5`, `1.0` = kit's own).
    pub ring: f32,
    /// Attack sharpness (`-1` = soft let-in, `0` = own, `+1` = hard strike).
    pub attack: f32,
}

/// Kit-wide feel passed into each piece strike.
#[derive(Clone, Copy)]
struct KitFeel {
    wires: f32,
    age: f32,
    low_clap: bool,
}

impl Articulation {
    pub const NONE: Articulation = Articulation {
        place: -1.0,
        damp: 0.0,
        bright: 0.0,
        ring: 1.0,
        attack: 0.0,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KitKind {
    Storm,
    Tight,
    Metal,
    Garage,
    Studio,
    Tr808,
    Tr909,
    LowClap,
}

impl KitKind {
    fn is_acoustic(self) -> bool {
        matches!(
            self,
            KitKind::Storm | KitKind::Tight | KitKind::Metal | KitKind::Garage | KitKind::Studio
        )
    }
}

/// A hit waiting for its moment (stutters land half a step late).
#[derive(Clone, Copy, Debug)]
struct Queued {
    hit: Hit,
    vel: f32,
    pitch: f32,
    gain: f32,
    art: Articulation,
    wait: u32,
}

const QUEUE: usize = 32;

/// Stage kit (22" maple kick, medium pillow, felt beater): calibrated against
/// CrocellKit (CC BY 4.0) with 60-120 Hz chest modes alongside the 48 Hz sub.
const STAGE_KICK: DrumTone = DrumTone {
    hz: 48.0,
    ring: 0.36,
    damp: 0.85,
    dull: 0.60,
    drop: 0.72,
    drop_time: 0.007,
    contact: 0.0014,
    stick: 0.60,
    beater: 0.40,
    press: 0.45,
    ..DrumTone::KICK
};

/// Tight kit (20" dry damped kick, hard felt/wood beater, short tail).
const TIGHT_KICK: DrumTone = DrumTone {
    hz: 58.0,
    ring: 0.28,
    damp: 0.95,
    dull: 0.58,
    drop: 0.82,
    drop_time: 0.006,
    contact: 0.0010,
    stick: 0.70,
    knock: 4200.0,
    beater: 0.55,
    press: 0.65,
    ..DrumTone::KICK
};

/// Metal kit (22" heavily muffled double-kick cannon, plastic/wood clicker):
/// calibrated against MuldjordKit3 (CC BY 4.0) for fast 60-70 ms T20 articulation.
const METAL_KICK: DrumTone = DrumTone {
    hz: 44.0,
    ring: 0.24,
    damp: 1.15,
    dull: 0.50,
    drop: 0.98,
    drop_time: 0.005,
    contact: 0.0008,
    stick: 0.90,
    knock: 4600.0,
    beater: 0.78,
    press: 1.0,
    ..DrumTone::KICK
};

/// Garage kit (22" wide-open un-pillowed kick, soft felt thud, long boomy shell):
/// calibrated against ShittyKit (CC BY 4.0).
const GARAGE_KICK: DrumTone = DrumTone {
    hz: 53.0,
    ring: 0.68,
    damp: 0.55,
    dull: 0.72,
    drop: 0.50,
    drop_time: 0.009,
    contact: 0.0018,
    stick: 0.42,
    knock: 2200.0,
    beater: 0.26,
    press: 0.55,
    ..DrumTone::KICK
};

/// Studio kit (20" warm felt jazz-funk kick: round chest, controlled ring).
const STUDIO_KICK: DrumTone = DrumTone {
    hz: 52.0,
    ring: 0.46,
    damp: 0.80,
    dull: 0.75,
    drop: 0.45,
    drop_time: 0.008,
    contact: 0.0017,
    stick: 0.38,
    knock: 2600.0,
    beater: 0.28,
    press: 0.35,
    ..DrumTone::KICK
};

/// How loud a modal acoustic kick is in the kit (calibrated to match full kit level).
const BEATEN: f32 = 4.9;

/// Stage kit snare (14x5.5" maple, CrocellKit-calibrated: strong 400-2k body + crisp wires).
const STORM_SNARE: DrumTone = DrumTone {
    hz: 185.0,
    ring: 0.38,
    damp: 0.32,
    dull: 0.22,
    stick: 0.32,
    knock: 2500.0,
    wires: 0.48,
    rattle: 0.25,
    press: 1.45,
    ..DrumTone::SNARE
};

/// Tight kit snare (13" high-tuned dry snare: fast crack, snappy wires).
const TIGHT_SNARE: DrumTone = DrumTone {
    hz: 232.0,
    ring: 0.24,
    damp: 0.40,
    dull: 0.22,
    stick: 0.42,
    knock: 3200.0,
    wires: 0.56,
    rattle: 0.15,
    press: 2.2,
    ..DrumTone::SNARE
};

/// Metal kit snare (14x6.5" brass/steel crack: MuldjordKit3-calibrated upper mid bite).
const METAL_SNARE: DrumTone = DrumTone {
    hz: 206.0,
    ring: 0.30,
    damp: 0.28,
    dull: 0.15,
    stick: 0.55,
    knock: 3400.0,
    wires: 0.55,
    rattle: 0.20,
    press: 2.5,
    ..DrumTone::SNARE
};

/// Garage kit snare (14x6.5" deep loose-wire raw snare: ShittyKit-calibrated ring & buzz).
const GARAGE_SNARE: DrumTone = DrumTone {
    hz: 162.0,
    ring: 0.58,
    damp: 0.22,
    dull: 0.26,
    stick: 0.36,
    knock: 2100.0,
    wires: 0.72,
    rattle: 0.38,
    press: 1.8,
    ..DrumTone::SNARE
};

/// Studio kit snare (14x5" woody warm silky snare with wide dynamic nuance).
const STUDIO_SNARE: DrumTone = DrumTone {
    hz: 196.0,
    ring: 0.34,
    damp: 0.35,
    dull: 0.30,
    stick: 0.28,
    knock: 2200.0,
    wires: 0.44,
    rattle: 0.24,
    press: 1.1,
    ..DrumTone::SNARE
};

/// Acoustic kit cymbal sets, calibrated against CrocellKit, MuldjordKit3, and ShittyKit:
/// - Closed hats sit crisp at 8-9 kHz with tight low mid-body; `open()` lowers shimmer
///   and opens 400-2k Hz bronze body so open hats sit 2 kHz darker (~6-6.8 kHz).
/// - Crashes center in 2-6 kHz (~4.2-4.8 kHz centroid) with 32-65 ms chaotic bloom.
/// - Rides carry a high-crest stick ping over dry shimmering wash.
const STAGE_CYMBALS: [MetalTone; 4] = [
    MetalTone {
        low: 500.0,
        shimmer: 9800.0,
        wash: 0.50,
        clang: 0.0,
        trash: 0.18,
        stick: 0.65,
        bloom: 0.0,
        ring: 0.14,
        sizzle: 0.18,
        body: 0.09,
        body_ring: 0.07,
    },
    MetalTone {
        low: 310.0,
        shimmer: 4600.0,
        wash: 0.24,
        clang: 0.15,
        trash: 0.0,
        stick: 2.4,
        bloom: 0.004,
        ring: 3.8,
        sizzle: 0.0,
        body: 0.55,
        body_ring: 0.90,
    },
    MetalTone {
        low: 360.0,
        shimmer: 2850.0,
        wash: 0.64,
        clang: 0.07,
        trash: 0.28,
        stick: 0.35,
        bloom: 0.052,
        ring: 3.6,
        sizzle: 0.0,
        body: 1.45,
        body_ring: 0.85,
    },
    MetalTone {
        low: 340.0,
        shimmer: 2900.0,
        wash: 0.46,
        clang: 0.12,
        trash: 0.52,
        stick: 0.55,
        bloom: 0.014,
        ring: 1.5,
        sizzle: 0.0,
        body: 0.75,
        body_ring: 0.70,
    },
];

const TIGHT_CYMBALS: [MetalTone; 4] = [
    MetalTone {
        low: 560.0,
        shimmer: 10_400.0,
        wash: 0.45,
        clang: 0.0,
        trash: 0.15,
        stick: 0.70,
        bloom: 0.0,
        ring: 0.08,
        sizzle: 0.10,
        body: 0.07,
        body_ring: 0.05,
    },
    MetalTone {
        low: 365.0,
        shimmer: 5100.0,
        wash: 0.20,
        clang: 0.14,
        trash: 0.0,
        stick: 2.6,
        bloom: 0.003,
        ring: 1.8,
        sizzle: 0.0,
        body: 0.45,
        body_ring: 0.50,
    },
    MetalTone {
        low: 430.0,
        shimmer: 3200.0,
        wash: 0.58,
        clang: 0.06,
        trash: 0.25,
        stick: 0.42,
        bloom: 0.036,
        ring: 1.5,
        sizzle: 0.0,
        body: 1.15,
        body_ring: 0.50,
    },
    MetalTone {
        low: 390.0,
        shimmer: 3300.0,
        wash: 0.44,
        clang: 0.10,
        trash: 0.48,
        stick: 0.60,
        bloom: 0.008,
        ring: 0.75,
        sizzle: 0.0,
        body: 0.60,
        body_ring: 0.42,
    },
];

const METAL_CYMBALS: [MetalTone; 4] = [
    MetalTone {
        low: 540.0,
        shimmer: 10_200.0,
        wash: 0.48,
        clang: 0.0,
        trash: 0.28,
        stick: 0.75,
        bloom: 0.0,
        ring: 0.11,
        sizzle: 0.22,
        body: 0.08,
        body_ring: 0.06,
    },
    MetalTone {
        low: 340.0,
        shimmer: 5300.0,
        wash: 0.18,
        clang: 0.24,
        trash: 0.08,
        stick: 3.1,
        bloom: 0.003,
        ring: 2.8,
        sizzle: 0.0,
        body: 0.45,
        body_ring: 0.75,
    },
    MetalTone {
        low: 390.0,
        shimmer: 2950.0,
        wash: 0.66,
        clang: 0.06,
        trash: 0.36,
        stick: 0.48,
        bloom: 0.032,
        ring: 2.6,
        sizzle: 0.0,
        body: 1.45,
        body_ring: 0.72,
    },
    MetalTone {
        low: 290.0,
        shimmer: 3100.0,
        wash: 0.50,
        clang: 0.18,
        trash: 0.72,
        stick: 0.70,
        bloom: 0.010,
        ring: 1.4,
        sizzle: 0.0,
        body: 1.00,
        body_ring: 0.80,
    },
];

const GARAGE_CYMBALS: [MetalTone; 4] = [
    MetalTone {
        low: 440.0,
        shimmer: 8200.0,
        wash: 0.62,
        clang: 0.05,
        trash: 0.35,
        stick: 0.45,
        bloom: 0.0,
        ring: 0.20,
        sizzle: 0.42,
        body: 0.15,
        body_ring: 0.14,
    },
    MetalTone {
        low: 295.0,
        shimmer: 3800.0,
        wash: 0.48,
        clang: 0.18,
        trash: 0.28,
        stick: 1.4,
        bloom: 0.020,
        ring: 3.4,
        sizzle: 0.0,
        body: 1.10,
        body_ring: 1.20,
    },
    MetalTone {
        low: 330.0,
        shimmer: 2100.0,
        wash: 0.72,
        clang: 0.12,
        trash: 0.48,
        stick: 0.30,
        bloom: 0.065,
        ring: 4.0,
        sizzle: 0.0,
        body: 2.10,
        body_ring: 1.15,
    },
    MetalTone {
        low: 310.0,
        shimmer: 2500.0,
        wash: 0.55,
        clang: 0.16,
        trash: 0.68,
        stick: 0.45,
        bloom: 0.018,
        ring: 1.8,
        sizzle: 0.0,
        body: 1.10,
        body_ring: 0.95,
    },
];

const STUDIO_CYMBALS: [MetalTone; 4] = [
    MetalTone {
        low: 470.0,
        shimmer: 8800.0,
        wash: 0.46,
        clang: 0.0,
        trash: 0.08,
        stick: 0.60,
        bloom: 0.0,
        ring: 0.12,
        sizzle: 0.16,
        body: 0.08,
        body_ring: 0.07,
    },
    MetalTone {
        low: 285.0,
        shimmer: 4200.0,
        wash: 0.28,
        clang: 0.20,
        trash: 0.05,
        stick: 2.5,
        bloom: 0.005,
        ring: 4.2,
        sizzle: 0.0,
        body: 0.85,
        body_ring: 1.20,
    },
    MetalTone {
        low: 375.0,
        shimmer: 2550.0,
        wash: 0.58,
        clang: 0.08,
        trash: 0.14,
        stick: 0.32,
        bloom: 0.048,
        ring: 3.0,
        sizzle: 0.0,
        body: 1.55,
        body_ring: 0.95,
    },
    MetalTone {
        low: 330.0,
        shimmer: 2650.0,
        wash: 0.42,
        clang: 0.10,
        trash: 0.34,
        stick: 0.45,
        bloom: 0.015,
        ring: 1.5,
        sizzle: 0.0,
        body: 0.90,
        body_ring: 0.80,
    },
];

/// How loud the toms and the snares are in the kit (pressed acoustic toms).
const TOMS_LEVEL: f32 = 2.85;
const SNARES: f32 = 2.35;

/// Samples a [`Plate`]'s way to the microphones over the kit holds.
const OVERHEAD: usize = 128;
/// Seconds a cymbal takes to reach the pair over the kit, and how much
/// sooner the near one than the far one (all the way to one side), and
/// how loud the pair hear it against its close microphone.
const OVER_AT: f32 = 0.0013;
const OVER_SIDE: f32 = 0.0005;
const OVER_LEVEL: f32 = 0.35;

/// A cymbal as the kit's microphones hear it: its close one, at its
/// place, and the pair over the kit, which it reaches a little over a
/// thousandth of a second later (the near side sooner), through different
/// air to each, so its two sides are not one sound twice (as dsp's
/// [`Drum::run_stereo`] hears a head).
#[derive(Clone)]
struct Plate {
    rate: f32,
    metal: Metal,
    way: Ring<f32>,
    air: [Biquad; 2],
}

impl Plate {
    /// The cymbal `plate` ([`Metal::plate`]), its turbulence `seed`'s.
    fn new(rate: f32, plate: u32, seed: u32, tone: MetalTone) -> Box<Plate> {
        Box::new(Plate {
            rate,
            metal: Metal::plate(rate, plate, seed, tone),
            way: Ring::new(OVERHEAD),
            air: [
                Biquad::allpass(rate, 2400.0, 0.7),
                Biquad::allpass(rate, 5200.0, 0.7),
            ],
        })
    }

    /// A machine plate: no per-stroke human variation.
    fn steady(rate: f32, plate: u32, seed: u32, tone: MetalTone) -> Box<Plate> {
        let mut p = Plate::new(rate, plate, seed, tone);
        p.metal = p.metal.steady();
        p
    }

    fn run(&mut self, pan: f32, overhead: f32) -> (f32, f32) {
        let close = self.metal.run();
        self.way.push(close);
        let way = &self.way;
        let rate = self.rate;
        let heard = |side: f32| {
            let seconds = OVER_AT + OVER_SIDE * (1.0 + side * pan);
            way.back(((seconds * rate) as usize).clamp(1, OVERHEAD - 1))
        };
        let (left, right) = (heard(1.0), heard(-1.0));
        let [a, b] = &mut self.air;
        let (gl, gr) = equal_power(pan);
        let over = OVER_LEVEL * overhead;
        (
            close * gl + a.run(left) * over,
            close * gr + b.run(right) * over,
        )
    }
}

/// One drum or cymbal of a kit: an acoustic one of dsp's or a circuit of
/// a drum machine's.
#[derive(Clone)]
enum Piece {
    /// A head heard close and from overhead ([`Drum::run_stereo`]).
    Drum(Box<Drum>),
    /// A head heard close, with a little of the pair over the kit (a
    /// snare or kick: its close microphone is most of it, [`SNARE_OVER`]).
    Close(Box<Drum>),
    /// A cymbal heard close and from overhead ([`Plate`]).
    Metal(Box<Plate>),
    Kick808(Kick808),
    Snare808(Snare808),
    Clap808(Clap808),
    Hat808(Hat808),
    Cymbal808(Cymbal808),
    Tom808(Tom808),
    Kick909(Kick909),
    Snare909(Snare909),
    Clap909(Clap909),
    Hat909(Hat909),
    Ride909(Ride909),
    Tom909(Tom909),
    Bell(Bell),
    Cowbell808(Cowbell808),
}

impl Piece {
    fn done(&self) -> bool {
        match self {
            Piece::Drum(p) | Piece::Close(p) => p.done(),
            Piece::Metal(p) => p.metal.done(),
            Piece::Kick808(p) => p.done(),
            Piece::Snare808(p) => p.done(),
            Piece::Clap808(p) => p.done(),
            Piece::Hat808(p) => p.done(),
            Piece::Cymbal808(p) => p.done(),
            Piece::Tom808(p) => p.done(),
            Piece::Kick909(p) => p.done(),
            Piece::Snare909(p) => p.done(),
            Piece::Clap909(p) => p.done(),
            Piece::Hat909(p) => p.done(),
            Piece::Ride909(p) => p.done(),
            Piece::Tom909(p) => p.done(),
            Piece::Bell(p) => p.done(),
            Piece::Cowbell808(p) => p.done(),
        }
    }

    /// A copy of it whose lines overhead are empty: a template to restore
    /// one like it from, cloned without allocating.
    fn template(&self) -> Piece {
        match self {
            Piece::Drum(p) => Piece::Drum(Box::new(p.template())),
            Piece::Close(p) => Piece::Close(Box::new(p.template())),
            Piece::Metal(p) => Piece::Metal(Box::new(Plate {
                way: Ring::default(),
                ..(**p).clone()
            })),
            other => other.clone(),
        }
    }

    /// Back to `template`'s state, in place: its boxes and its lines kept
    /// (emptied), nothing allocated or freed.
    fn restore(&mut self, template: &Piece) {
        match (self, template) {
            (Piece::Drum(p), Piece::Drum(t)) | (Piece::Close(p), Piece::Close(t)) => p.restore(t),
            (Piece::Metal(p), Piece::Metal(t)) => {
                let mut way = std::mem::take(&mut p.way);
                way.clear();
                p.metal = t.metal;
                p.air = t.air;
                p.way = way;
            }
            (Piece::Kick808(p), Piece::Kick808(t)) => *p = *t,
            (Piece::Snare808(p), Piece::Snare808(t)) => *p = *t,
            (Piece::Clap808(p), Piece::Clap808(t)) => *p = *t,
            (Piece::Hat808(p), Piece::Hat808(t)) => *p = *t,
            (Piece::Cymbal808(p), Piece::Cymbal808(t)) => *p = *t,
            (Piece::Tom808(p), Piece::Tom808(t)) => *p = *t,
            (Piece::Kick909(p), Piece::Kick909(t)) => *p = *t,
            (Piece::Snare909(p), Piece::Snare909(t)) => *p = *t,
            (Piece::Clap909(p), Piece::Clap909(t)) => *p = *t,
            (Piece::Hat909(p), Piece::Hat909(t)) => *p = *t,
            (Piece::Ride909(p), Piece::Ride909(t)) => *p = *t,
            (Piece::Tom909(p), Piece::Tom909(t)) => *p = *t,
            (Piece::Bell(p), Piece::Bell(t)) => *p = *t,
            (Piece::Cowbell808(p), Piece::Cowbell808(t)) => *p = *t,
            // (A template is made from the piece itself: never another.)
            _ => {}
        }
    }

    /// Strikes it at `vel`, tuned to `hz` where it is a drum with a note
    /// (a cymbal, a hat or a clap: `ratio` times its own tuning), applying
    /// per-stroke [`Articulation`] and kit-wide `wires` tension.
    fn hit(&mut self, vel: f32, hz: f32, ratio: f32, art: Articulation, feel: KitFeel) {
        let KitFeel {
            wires,
            age,
            low_clap,
        } = feel;
        let damp = if art.damp.is_finite() {
            art.damp.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let bright = if art.bright.is_finite() {
            art.bright.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let ring = if art.ring.is_finite() {
            art.ring.clamp(0.25, 2.5)
        } else {
            1.0
        };
        let attack = if art.attack.is_finite() {
            art.attack.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let age = if age.is_finite() {
            age.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let place = if art.place.is_finite() && art.place >= 0.0 {
            Some(art.place.clamp(0.0, 1.0))
        } else {
            None
        };
        let decay_scale = ring / (1.0 + 3.5 * damp);
        let place_bias = place.map_or(0.0, |p| (p - 0.3) * 0.6);
        let default_mach =
            art == Articulation::NONE && (wires - 1.0).abs() < 1e-4 && age.abs() < 1e-4;
        match self {
            Piece::Drum(p) | Piece::Close(p) => {
                p.place = place;
                p.damp = damp;
                p.bright = bright;
                p.ring_scale = ring;
                p.wires_scale = wires;
                p.wear = age;
                p.attack = attack;
                p.hit(vel);
            }
            Piece::Metal(p) => {
                p.metal.place = place.unwrap_or(0.5);
                p.metal.damp = damp;
                p.metal.bright = bright;
                p.metal.ring_scale = ring;
                p.metal.wear = age;
                p.metal.attack = attack;
                p.metal.hit_tuned(vel, ratio);
            }
            Piece::Kick808(p) => {
                p.tune = hz;
                if !default_mach {
                    p.decay = (0.9 * decay_scale).clamp(0.06, 4.0);
                    p.tone = (0.5 + 0.45 * bright - 0.25 * age + 0.25 * place_bias).clamp(0.0, 1.0);
                    p.attack = (0.5 + 0.45 * attack).clamp(0.0, 1.0);
                }
                p.hit(vel);
            }
            Piece::Snare808(p) => {
                p.tune = hz;
                if !default_mach {
                    let (bd, bt, bs) = if low_clap {
                        (0.30, 0.25, 0.45)
                    } else {
                        (0.22, 0.50, 0.60)
                    };
                    p.decay = (bd * decay_scale).clamp(0.04, 1.5);
                    p.tone = (bt + 0.35 * bright - 0.22 * age + 0.2 * place_bias).clamp(0.0, 1.0);
                    p.snappy = (bs * wires * (1.0 + 0.35 * attack)).clamp(0.0, 1.0);
                }
                p.hit(vel);
            }
            Piece::Clap808(p) => {
                let bd = if low_clap { 0.42 } else { 0.35 };
                if !default_mach {
                    p.decay = (bd * decay_scale * (0.75 + 0.25 * wires)).clamp(0.06, 1.5);
                }
                let shift =
                    2f32.powf(0.40 * bright - 0.30 * age + 0.20 * attack + 0.15 * place_bias);
                p.hit_tuned(vel, ratio * shift);
            }
            Piece::Hat808(p) => {
                p.tune = ratio * (1.0 + 0.08 * place_bias);
                if !default_mach {
                    p.tone = (7100.0 * 2f32.powf(0.5 * bright - 0.35 * age + 0.2 * attack))
                        .clamp(2200.0, 12000.0);
                    p.decay = (0.09 * decay_scale).clamp(0.015, 2.5);
                    p.long = (0.55 * decay_scale).clamp(0.08, 2.5);
                }
                p.hit(vel);
            }
            Piece::Cymbal808(p) => {
                p.tune = ratio * (1.0 + 0.08 * place_bias);
                if !default_mach {
                    p.tone = (0.5 + 0.45 * bright - 0.3 * age).clamp(0.0, 1.0);
                    p.decay = (0.8 * decay_scale).clamp(0.08, 4.0);
                }
                p.hit(vel);
            }
            Piece::Tom808(p) => {
                p.tune = hz;
                if !default_mach {
                    p.decay = (0.35 * decay_scale).clamp(0.05, 2.0);
                    p.attack = (0.5 + 0.45 * attack).clamp(0.0, 1.0);
                }
                p.hit(vel);
            }
            Piece::Kick909(p) => {
                p.tune = hz;
                if !default_mach {
                    p.decay = (0.35 * decay_scale).clamp(0.06, 2.0);
                    p.click = (0.6 + 0.35 * bright + 0.35 * attack - 0.2 * age + 0.2 * place_bias)
                        .clamp(0.0, 1.0);
                }
                p.hit(vel);
            }
            Piece::Snare909(p) => {
                p.tune = hz;
                if !default_mach {
                    p.tone = (0.5 + 0.45 * bright - 0.25 * age + 0.3 * place_bias).clamp(0.0, 1.0);
                    p.snappy =
                        (0.65 * wires * (1.0 + 0.35 * attack) * decay_scale.sqrt()).clamp(0.0, 1.0);
                }
                p.hit(vel);
            }
            Piece::Clap909(p) => {
                if !default_mach {
                    p.decay = (0.22 * decay_scale * (0.75 + 0.25 * wires)).clamp(0.05, 1.2);
                }
                let shift =
                    2f32.powf(0.40 * bright - 0.30 * age + 0.20 * attack + 0.15 * place_bias);
                p.hit_tuned(vel, ratio * shift);
            }
            Piece::Hat909(p) => {
                p.tune = ratio * (1.0 + 0.08 * place_bias + 0.1 * bright - 0.12 * age);
                if !default_mach {
                    p.decay = (0.08 * decay_scale).clamp(0.015, 2.5);
                    p.long = (0.55 * decay_scale).clamp(0.08, 2.5);
                }
                p.hit(vel);
            }
            Piece::Ride909(p) => {
                p.tune = 0.8 * ratio * (1.0 + 0.08 * place_bias + 0.1 * bright - 0.12 * age);
                if !default_mach {
                    p.decay = (1.1 * decay_scale).clamp(0.1, 4.0);
                }
                p.hit(vel);
            }
            Piece::Tom909(p) => {
                p.tune = hz;
                if !default_mach {
                    p.decay = (0.35 * decay_scale).clamp(0.05, 2.0);
                }
                p.hit(vel);
            }
            Piece::Bell(p) => p.hit(BellKind::Cowbell, vel, ratio),
            Piece::Cowbell808(p) => {
                p.tune = ratio;
                p.hit(vel);
            }
        }
    }

    /// A hand on it, where a hand can stop it; false where it cannot (a
    /// drum machine's drum rings out its circuit).
    fn choke(&mut self) -> bool {
        match self {
            Piece::Drum(p) | Piece::Close(p) => p.choke(),
            Piece::Metal(p) => p.metal.choke(),
            Piece::Hat808(p) => p.choke(),
            Piece::Cymbal808(p) => p.choke(),
            Piece::Hat909(p) => p.choke(),
            Piece::Ride909(p) => p.choke(),
            Piece::Bell(p) => p.choke(),
            _ => return false,
        }
        true
    }

    /// One sample, placed at `pan`: a head through its close microphone
    /// and the pair over the kit, anything else at its place.
    fn run(&mut self, pan: f32, overhead: f32) -> (f32, f32) {
        let y = match self {
            Piece::Drum(p) => return p.run_over(pan, 0.3 * overhead),
            Piece::Close(p) => {
                let (l, r) = p.run_over(pan, SNARE_OVER * overhead);
                return (l * SNARE_MICS, r * SNARE_MICS);
            }
            Piece::Metal(p) => return p.run(pan, overhead),
            Piece::Kick808(p) => p.run(),
            Piece::Snare808(p) => p.run(),
            Piece::Clap808(p) => p.run(),
            Piece::Hat808(p) => p.run(),
            Piece::Cymbal808(p) => p.run(),
            Piece::Tom808(p) => p.run(),
            Piece::Kick909(p) => p.run(),
            Piece::Snare909(p) => p.run(),
            Piece::Clap909(p) => p.run(),
            Piece::Hat909(p) => p.run(),
            Piece::Ride909(p) => p.run(),
            Piece::Tom909(p) => p.run(),
            Piece::Bell(p) => p.run(),
            Piece::Cowbell808(p) => p.run(),
        };
        let (l, r) = equal_power(pan);
        (y * l, y * r)
    }
}

/// The few of one piece a kit takes in turn (a stroke on one still
/// ringing rings on beside it), where each sits on the stage, how loud
/// they are against the kit, and what a hush has left of each.
#[derive(Clone)]
struct Pieces<const N: usize> {
    rate: f32,
    each: [Piece; N],
    pans: [f32; N],
    fades: [f32; N],
    gain: f32,
    /// What a song sets its level to ([`Trims`]), times `gain`.
    trim: f32,
    turn: usize,
    /// Each one's level from the stroke that struck it last (a piece's own
    /// trim, apart from how hard it was struck), and the next stroke's.
    levels: [f32; N],
    stroke: f32,
}

impl<const N: usize> Pieces<N> {
    fn new(rate: f32, gain: f32, pans: [f32; N], made: impl FnMut(usize) -> Piece) -> Pieces<N> {
        Pieces {
            rate,
            each: std::array::from_fn(made),
            pans,
            fades: [1.0; N],
            gain,
            trim: 1.0,
            turn: 0,
            levels: [1.0; N],
            stroke: 1.0,
        }
    }

    fn template(&self) -> Pieces<N> {
        Pieces {
            rate: self.rate,
            each: self.each.each_ref().map(Piece::template),
            pans: self.pans,
            fades: self.fades,
            gain: self.gain,
            trim: self.trim,
            turn: self.turn,
            levels: self.levels,
            stroke: self.stroke,
        }
    }

    fn restore(&mut self, t: &Pieces<N>) {
        for (p, q) in self.each.iter_mut().zip(&t.each) {
            p.restore(q);
        }
        (self.pans, self.fades) = (t.pans, t.fades);
        (self.gain, self.turn) = (t.gain, t.turn);
        (self.levels, self.stroke) = (t.levels, t.stroke);
    }

    /// Whether every one of them has rung out (or been faded out).
    fn quiet(&self) -> bool {
        self.each
            .iter()
            .zip(&self.fades)
            .all(|(p, f)| *f <= 0.0 || p.done())
    }

    /// The next of them, for a stroke, at full level again: each in turn,
    /// struck again as it rings (as one drum is; no note is lost).
    fn next(&mut self) -> Option<&mut Piece> {
        self.turn = (self.turn + 1) % N.max(1);
        if let Some(f) = self.fades.get_mut(self.turn) {
            *f = 1.0;
        }
        if let Some(l) = self.levels.get_mut(self.turn) {
            *l = self.stroke;
        }
        self.each.get_mut(self.turn)
    }

    fn hit(&mut self, vel: f32, hz: f32, ratio: f32, art: Articulation, feel: KitFeel) {
        if let Some(p) = self.next() {
            p.hit(vel, hz, ratio, art, feel);
        }
    }

    /// Every one of them stopped: by a hand where one stops it, faded out
    /// in 15 ms where none can.
    fn choke(&mut self) {
        for (p, f) in self.each.iter_mut().zip(&mut self.fades) {
            if !p.choke() && !p.done() {
                *f = f.min(0.999);
            }
        }
    }

    fn run(&mut self, l: &mut f32, r: &mut f32, overhead: f32) {
        let step = 1.0 / (0.015 * self.rate);
        let gain = self.gain * self.trim;
        for (((p, pan), fade), level) in (self.each.iter_mut().zip(self.pans))
            .zip(&mut self.fades)
            .zip(self.levels)
        {
            if *fade <= 0.0 || p.done() {
                continue;
            }
            let (a, b) = p.run(pan, overhead);
            *l += a * gain * level * *fade;
            *r += b * gain * level * *fade;
            if *fade < 1.0 {
                *fade = (*fade - step).max(0.0);
            }
        }
    }
}

/// The kit: a kick, snares, toms, hats (closed and open), rides, crashes,
/// chinas, bells (a cowbell or an agogo) and claps, a few of each taken in
/// turn, and a kettle drum of
/// its own; each sits where it would on a stage. The acoustic kits'
/// heads are dsp's two-headed drums heard close and from overhead, their
/// cymbals dsp's plates, which brighten as they are struck harder; the
/// drum machines' are their circuits ([`dsp::machine`]).
pub struct Kit {
    kicks: Pieces<3>,
    snares: Pieces<3>,
    toms: Pieces<3>,
    hats: Pieces<2>,
    open: Pieces<2>,
    rides: Pieces<2>,
    crashes: Pieces<3>,
    chinas: Pieces<2>,
    bells: Pieces<2>,
    claps: Pieces<2>,
    hands: [Hand; 8],
    hand: usize,
    queue: [Option<Queued>; QUEUE],
    pub level: f32,
    /// The kick's tuning (1 is the kit's own note).
    pub kick_pitch: f32,
    /// Kit-wide snare wire tension (`0..2`, `1.0` = kit's own).
    wires: f32,
    /// Kit-wide hi-hat pedal openness (`< 0` = own closed/open, `0..1` = closed..open).
    pedal: f32,
    /// Kit-wide preamp saturation drive (linear gain >= 1.0, `1.0` = clean),
    /// smoothed per sample so sweeping drive never clicks.
    drive: f32,
    drive_cur: f32,
    /// Overhead microphone blend (`0..2`, `1.0` = kit's own), smoothed per sample.
    overhead: f32,
    overhead_cur: f32,
    age: f32,
    kind: KitKind,
    rate: f32,
    /// Each group's tuning (a ratio) and level, as a song sets them.
    trims: Trims,
}

/// Each group of a kit's pieces, as its outputs and its trims know them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Kick,
    Snare,
    /// The hats, closed and open.
    Hats,
    Toms,
    /// The ride, the crashes and the chinas, and the bells (a cowbell, an
    /// agogo).
    Cymbals,
    /// Claps and what hands play (a clap, a timpani).
    Hands,
}

/// How many [`Group`]s there are.
pub const GROUPS: usize = 6;

impl Group {
    pub const ALL: [Group; GROUPS] = [
        Group::Kick,
        Group::Snare,
        Group::Hats,
        Group::Toms,
        Group::Cymbals,
        Group::Hands,
    ];

    /// The group a stroke sounds in.
    pub fn of(hit: Hit) -> Group {
        match hit {
            Hit::Kick => Group::Kick,
            Hit::Snare | Hit::Ghost => Group::Snare,
            Hit::Hat | Hit::OpenHat => Group::Hats,
            Hit::Tom(_) => Group::Toms,
            Hit::Ride | Hit::Crash | Hit::China | Hit::Cowbell | Hit::Agogo => Group::Cymbals,
            Hit::Clap | Hit::Timpani(_) => Group::Hands,
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// A kit's tunings (a ratio of each group's own) and levels (a gain), by
/// [`Group`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trims {
    pub tune: [f32; GROUPS],
    pub level: [f32; GROUPS],
}

impl Trims {
    pub const NONE: Trims = Trims {
        tune: [1.0; GROUPS],
        level: [1.0; GROUPS],
    };
}

/// The pans of a drum machine's few of a piece, as a break is heard: near
/// the middle, the hats a little right and the ride as little left (each
/// keeps time: off to one side it leans the whole top of a mix there), the
/// crashes and chinas either side of it, the toms across.
const KICKS: [f32; 3] = [0.0; 3];
const SNARE_PAN: [f32; 3] = [-0.05; 3];
const HATS: [f32; 2] = [0.1, 0.09];
const RIDES: [f32; 2] = [-0.1, -0.09];
const CRASHES: [f32; 3] = [0.2, -0.2, 0.15];
const CHINAS: [f32; 2] = [0.2, -0.2];
const CLAPS: [f32; 2] = [0.08, -0.04];
/// The acoustic kits' pieces as the drummer has them (as the modelled
/// kits stand), heard as a break is, near the middle: the hats a little
/// left and the ride as little right (each keeps time, and each holds the
/// other's side up), the china a little further, the crashes either side;
/// each cymbal's few at one place, as they are one plate.
const DRUMMER_HATS: [f32; 2] = [-0.1, -0.09];
const DRUMMER_RIDES: [f32; 2] = [0.1, 0.09];
const DRUMMER_CRASHES: [f32; 3] = [-0.2, 0.2, -0.15];
const DRUMMER_CHINAS: [f32; 2] = [0.15, 0.14];
/// A cowbell (or an agogo) on the kit, near the middle (it keeps time),
/// and how loud against the kit.
const BELL_PANS: [f32; 2] = [0.08, 0.08];
const BELLS_LEVEL: f32 = 0.5;
/// How loud the pair over the kit hears a snare against its close
/// microphone, and what the three are turned to so the snare is as loud
/// as its close one alone was.
const SNARE_OVER: f32 = 0.18;
const SNARE_MICS: f32 = 0.9;
/// The toms by pitch: on a drum machine a high one right and a floor tom
/// left; on an acoustic kit, as the drummer has them, the other way.
fn tom_pan(hz: f32, drummer: bool) -> f32 {
    let pan = if hz > 140.0 {
        0.4
    } else if hz > 100.0 {
        0.0
    } else {
        -0.4
    };
    if drummer { -pan } else { pan }
}

impl Kit {
    /// The stage kit: a big 22" modal kick, warm 14" maple snare, singing toms,
    /// and body-calibrated B20 cymbals (CrocellKit-calibrated, CC BY 4.0).
    pub fn new(rate: f32, seed: u32) -> Kit {
        Kit::acoustic(
            rate,
            seed,
            KitKind::Storm,
            STAGE_KICK,
            STORM_SNARE,
            STAGE_CYMBALS,
        )
    }

    /// A dry tight kit for a low dense mix: damped 20" kick, high crisp 13" snare,
    /// tight toms and fast dry cymbals.
    pub fn tight(rate: f32, seed: u32) -> Kit {
        let mut kit = Kit::acoustic(
            rate,
            seed,
            KitKind::Tight,
            TIGHT_KICK,
            TIGHT_SNARE,
            TIGHT_CYMBALS,
        );
        kit.toms.gain *= 1.25;
        kit
    }

    /// A modern metal kit (MuldjordKit3-calibrated): fast muffled 22" double-kick
    /// cannon, high-crack brass snare, pitch-gliding toms, bright cutting cymbals
    /// and a ferocious trash china.
    pub fn metal(rate: f32, seed: u32) -> Kit {
        let mut kit = Kit::acoustic(
            rate,
            seed,
            KitKind::Metal,
            METAL_KICK,
            METAL_SNARE,
            METAL_CYMBALS,
        );
        kit.toms.gain *= 1.15;
        kit
    }

    /// A raw garage/punk kit (ShittyKit-calibrated): wide-open un-pillowed kick,
    /// deep loose-wire snare, booming resonant toms, and dark sloshy cymbals.
    pub fn garage(rate: f32, seed: u32) -> Kit {
        Kit::acoustic(
            rate,
            seed,
            KitKind::Garage,
            GARAGE_KICK,
            GARAGE_SNARE,
            GARAGE_CYMBALS,
        )
    }

    /// A warm dry studio/jazz-funk kit: round 20" felt kick, silky expressive
    /// woody snare, melodic singing toms, and dark complex cymbals.
    pub fn studio(rate: f32, seed: u32) -> Kit {
        Kit::acoustic(
            rate,
            seed,
            KitKind::Studio,
            STUDIO_KICK,
            STUDIO_SNARE,
            STUDIO_CYMBALS,
        )
    }

    fn acoustic(
        rate: f32,
        seed: u32,
        kind: KitKind,
        kick: DrumTone,
        snare: DrumTone,
        [hat, ride, crash, china]: [MetalTone; 4],
    ) -> Kit {
        // (A rate that is no rate is the one rate.)
        let rate = if rate.is_finite() && rate >= 1.0 {
            rate
        } else {
            SR
        };
        let s = |i: usize| seed ^ (i as u32 * 7919 + 1);
        // (Each of a cymbal's few is the one plate, `cast`; the crashes
        // are crashes of their own.)
        let metal = |cast: usize, i: usize, tone: MetalTone| {
            Piece::Metal(Plate::new(rate, s(cast), s(i), tone))
        };
        Kit {
            kicks: Pieces::new(rate, BEATEN, KICKS, |i| {
                Piece::Close(Box::new(Drum::new(rate, s(i), kick)))
            }),
            snares: Pieces::new(rate, SNARES, SNARE_PAN, |i| {
                Piece::Close(Box::new(Drum::new(rate, s(20 + i), snare)))
            }),
            toms: Pieces::new(rate, TOMS_LEVEL, [-0.4, 0.0, 0.4], |i| {
                Piece::Drum(Box::new(Drum::new(rate, s(10 + i), DrumTone::TOM)))
            }),
            hats: Pieces::new(rate, 0.6, DRUMMER_HATS, |i| metal(30, 30 + i, hat)),
            open: Pieces::new(rate, 0.6, DRUMMER_HATS, |i| metal(30, 35 + i, hat.open())),
            rides: Pieces::new(rate, 0.6, DRUMMER_RIDES, |i| metal(40, 40 + i, ride)),
            crashes: Pieces::new(rate, 0.6, DRUMMER_CRASHES, |i| metal(50 + i, 50 + i, crash)),
            chinas: Pieces::new(rate, 0.6, DRUMMER_CHINAS, |i| metal(55, 55 + i, china)),
            bells: Pieces::new(rate, BELLS_LEVEL, BELL_PANS, |i| {
                Piece::Bell(Bell::new(rate, s(60 + i)))
            }),
            claps: Pieces::new(rate, 1.0, CLAPS, |_| {
                Piece::Clap808(Clap808::new(rate, seed))
            }),
            hands: std::array::from_fn(|i| Hand {
                rate,
                on: false,
                kind: HandKind::Clap,
                pan: 0.05,
                age: 0,
                len: 1,
                vel: 0.0,
                gain: 1.0,
                freq: 60.0,
                fade: 1.0,
                fade_step: 0.0,
                body: [Osc::new(rate, Wave::Sine); 2],
                band: Svf::new(rate, 1300.0, 1.0),
                noise: White::new(s(60 + i)),
                burst_offsets: [0.0, 0.011, 0.022],
                burst_decay: 90.0,
                tail_decay: 9.0,
                tail_level: 0.4,
                low_mix: 0.0,
                high_mix: 0.0,
                overtone_level: 1.4,
                overtone_ratio: 1.504,
            }),
            hand: 0,
            queue: [None; QUEUE],
            level: 0.8,
            kick_pitch: 1.0,
            wires: 1.0,
            pedal: -1.0,
            drive: 1.0,
            drive_cur: 1.0,
            overhead: 1.0,
            overhead_cur: 1.0,
            age: 0.0,
            kind,
            rate,
            trims: Trims::NONE,
        }
    }

    /// An 808: its circuits ([`dsp::machine`]): the bridged-T kick, toms
    /// and snare, the six squares of its hats and cymbal (no noise), the
    /// filtered bursts of its clap.
    pub fn tr808(rate: f32, seed: u32) -> Kit {
        let s = |i: usize| seed ^ (i as u32 * 7919 + 1);
        let mut kit = Kit::new(rate, seed);
        let rate = kit.rate;
        kit.kind = KitKind::Tr808;
        kit.kicks = Pieces::new(rate, 1.105, KICKS, |i| {
            let mut k = Kick808::new(rate, s(i));
            k.decay = 0.9;
            Piece::Kick808(k)
        });
        kit.snares = Pieces::new(rate, 2.7, SNARE_PAN, |i| {
            Piece::Snare808(Snare808::new(rate, s(20 + i)))
        });
        kit.toms = Pieces::new(rate, 1.0, [0.3, 0.0, -0.3], |i| {
            Piece::Tom808(Tom808::new(rate, s(10 + i)))
        });
        kit.hats = Pieces::new(rate, 1.0, HATS, |i| {
            Piece::Hat808(Hat808::new(rate, s(30 + i)))
        });
        kit.open = Pieces::new(rate, 1.0, HATS, |i| {
            let mut h = Hat808::new(rate, s(35 + i));
            h.open = true;
            Piece::Hat808(h)
        });
        kit.rides = Pieces::new(rate, 0.8, RIDES, |i| {
            Piece::Cymbal808(Cymbal808::new(rate, s(40 + i)))
        });
        kit.crashes = Pieces::new(rate, 1.0, CRASHES, |i| {
            Piece::Cymbal808(Cymbal808::new(rate, s(50 + i)))
        });
        kit.chinas = Pieces::new(rate, 1.0, CHINAS, |i| {
            let mut c = Cymbal808::new(rate, s(55 + i));
            (c.decay, c.tone) = (0.7, 0.8);
            Piece::Cymbal808(c)
        });
        kit.claps = Pieces::new(rate, 1.0, CLAPS, |i| {
            Piece::Clap808(Clap808::new(rate, s(60 + i)))
        });
        // (As loud against its snare as an acoustic kit's cowbell is.)
        kit.bells = Pieces::new(rate, 2.2, BELL_PANS, |i| {
            Piece::Cowbell808(Cowbell808::new(rate, s(65 + i)))
        });
        kit
    }

    /// A 909 for darksynth, house and dubstep: its circuits
    /// ([`dsp::machine`]): the swept kick and toms, the dry snare, the
    /// metal of its hats and ride, its clap; its crash a small real plate,
    /// as the machine's own was a recording of one.
    pub fn tr909(rate: f32, seed: u32) -> Kit {
        let s = |i: usize| seed ^ (i as u32 * 7919 + 1);
        let mut kit = Kit::new(rate, seed);
        let rate = kit.rate;
        kit.kind = KitKind::Tr909;
        kit.kicks = Pieces::new(rate, 1.45, KICKS, |i| {
            Piece::Kick909(Kick909::new(rate, s(i)))
        });
        kit.snares = Pieces::new(rate, 2.4, SNARE_PAN, |i| {
            Piece::Snare909(Snare909::new(rate, s(20 + i)))
        });
        kit.toms = Pieces::new(rate, 1.0, [0.3, 0.0, -0.3], |i| {
            Piece::Tom909(Tom909::new(rate, s(10 + i)))
        });
        kit.hats = Pieces::new(rate, 1.0, HATS, |i| {
            Piece::Hat909(Hat909::new(rate, s(30 + i)))
        });
        kit.open = Pieces::new(rate, 1.0, HATS, |i| {
            let mut h = Hat909::new(rate, s(35 + i));
            h.open = true;
            Piece::Hat909(h)
        });
        kit.rides = Pieces::new(rate, 1.0, RIDES, |i| {
            Piece::Ride909(Ride909::new(rate, s(40 + i)))
        });
        let crash = MetalTone {
            ring: 1.6,
            ..MetalTone::CRASH.sized(0.9)
        };
        kit.crashes = Pieces::new(rate, 0.6, CRASHES, |i| {
            Piece::Metal(Plate::steady(rate, s(50 + i), s(50 + i), crash))
        });
        let china = MetalTone {
            ring: 0.6,
            ..MetalTone::CHINA
        };
        kit.chinas = Pieces::new(rate, 0.6, CHINAS, |i| {
            Piece::Metal(Plate::steady(rate, s(55 + i), s(55 + i), china))
        });
        kit.claps = Pieces::new(rate, 1.0, CLAPS, |i| {
            Piece::Clap909(Clap909::new(rate, s(60 + i)))
        });
        // (Its snare is louder than a drummer's: its bells with it.)
        kit.bells = Pieces::new(rate, 0.8, BELL_PANS, |i| {
            Piece::Bell(Bell::new(rate, s(65 + i)))
        });
        kit
    }

    /// Dark, low-pitched clap and snare kit on an 808 base: thick 720 Hz clap
    /// body and deep low-snapped snare for dark trap and witch house.
    pub fn low_clap(rate: f32, seed: u32) -> Kit {
        let s = |i: usize| seed ^ (i as u32 * 7919 + 1);
        let mut kit = Kit::tr808(rate, seed);
        kit.kind = KitKind::LowClap;
        let rate = kit.rate;
        kit.claps = Pieces::new(rate, 1.2, CLAPS, |i| {
            let mut c = Clap808::new(rate, s(60 + i));
            c.tone = 720.0;
            c.decay = 0.42;
            Piece::Clap808(c)
        });
        kit.snares = Pieces::new(rate, 2.7, SNARE_PAN, |i| {
            let mut sn = Snare808::new(rate, s(20 + i));
            sn.tune = 145.0;
            sn.tone = 0.25;
            sn.decay = 0.30;
            sn.snappy = 0.45;
            Piece::Snare808(sn)
        });
        kit
    }

    /// Muted, dark physical-plate hi-hat kit on an 808 base: low 4.8 kHz
    /// shimmer, minimal sizzle, short tight ring — no bright square-wave fizz.
    pub fn dull_hat(rate: f32, seed: u32) -> Kit {
        const DULL_HAT: MetalTone = MetalTone {
            low: 380.0,
            shimmer: 4800.0,
            wash: 0.45,
            clang: 0.0,
            trash: 0.05,
            stick: 0.45,
            bloom: 0.0,
            ring: 0.06,
            sizzle: 0.03,
            body: 0.20,
            body_ring: 0.12,
        };
        const DULL_OPEN: MetalTone = MetalTone {
            ring: 0.24,
            sizzle: 0.05,
            ..DULL_HAT
        };
        let s = |i: usize| seed ^ (i as u32 * 7919 + 1);
        let mut kit = Kit::tr808(rate, seed);
        let rate = kit.rate;
        kit.hats = Pieces::new(rate, 0.75, HATS, |i| {
            Piece::Metal(Plate::steady(rate, s(30), s(30 + i), DULL_HAT))
        });
        kit.open = Pieces::new(rate, 0.75, HATS, |i| {
            Piece::Metal(Plate::steady(rate, s(30), s(35 + i), DULL_OPEN))
        });
        kit
    }

    /// Plays `hit` at `vel` after `wait` samples, pitched by `pitch`.
    pub fn hit(&mut self, hit: Hit, vel: f32, wait: u32, pitch: f32) {
        self.hit_styled(hit, vel, wait, pitch, 1.0, Articulation::NONE);
    }

    /// [`Kit::hit`], the struck piece heard at its own level `gain` (a
    /// factor: a trim on that piece alone, not how hard it is struck).
    pub fn hit_at(&mut self, hit: Hit, vel: f32, wait: u32, pitch: f32, gain: f32) {
        self.hit_styled(hit, vel, wait, pitch, gain, Articulation::NONE);
    }

    /// [`Kit::hit_at`] with per-stroke [`Articulation`] (`place`, `damp`, `bright`, `ring`).
    pub fn hit_styled(
        &mut self,
        hit: Hit,
        vel: f32,
        wait: u32,
        pitch: f32,
        gain: f32,
        art: Articulation,
    ) {
        if wait == 0 {
            self.strike(hit, vel, pitch, gain, art);
        } else if let Some(slot) = self.queue.iter_mut().find(|q| q.is_none()) {
            *slot = Some(Queued {
                hit,
                vel,
                pitch,
                gain,
                art,
                wait,
            });
        }
    }

    /// Moves the kit's hi-hat pedal (`< 0` = kit's own closed/open, `0..1` = closed..open).
    /// Closing the pedal while hats are ringing smoothly damps them without clicks.
    pub fn set_pedal(&mut self, pedal: f32) {
        let p = if pedal.is_finite() {
            pedal.clamp(-1.0, 1.0)
        } else {
            -1.0
        };
        let prev = self.pedal;
        self.pedal = p;
        for piece in self.hats.each.iter_mut().chain(self.open.each.iter_mut()) {
            match piece {
                Piece::Metal(pl) => pl.metal.set_pedal(p),
                Piece::Hat808(h) if p >= 0.0 && (prev < 0.0 || p < prev - 0.1) && p < 0.25 => {
                    h.choke();
                }
                Piece::Hat909(h) if p >= 0.0 && (prev < 0.0 || p < prev - 0.1) && p < 0.25 => {
                    h.choke();
                }
                _ => {}
            }
        }
    }

    /// Sets the snare throw-off / wire tension (`0` = snares off, `1` = normal, `2` = loose rattle).
    pub fn set_wires(&mut self, wires: f32) {
        self.wires = if wires.is_finite() {
            wires.clamp(0.0, 2.0)
        } else {
            1.0
        };
    }

    /// Sets the kit's preamp saturation drive in dB (`0` = clean, up to `18` dB).
    pub fn set_drive(&mut self, db: f32) {
        let db = if db.is_finite() {
            db.clamp(0.0, 18.0)
        } else {
            0.0
        };
        self.drive = if db <= 1e-4 {
            1.0
        } else {
            10f32.powf(db / 20.0)
        };
    }

    /// Sets the kit's overhead microphone blend (`0` = close alone, `1` = own, `2` = far).
    pub fn set_overhead(&mut self, overhead: f32) {
        self.overhead = if overhead.is_finite() {
            overhead.clamp(0.0, 2.0)
        } else {
            1.0
        };
    }

    /// Sets the kit's wear/patina (`-1` = new/crisp, `0` = own, `1` = worn/dark).
    pub fn set_age(&mut self, age: f32) {
        self.age = if age.is_finite() {
            age.clamp(-1.0, 1.0)
        } else {
            0.0
        };
    }

    /// Smoothly chokes all sounding pieces in `group` (e.g., hand grabbing a crash or closing hats).
    pub fn choke_group(&mut self, group: Group) {
        match group {
            Group::Kick => self.kicks.choke(),
            Group::Snare => self.snares.choke(),
            Group::Hats => {
                self.hats.choke();
                self.open.choke();
            }
            Group::Toms => self.toms.choke(),
            Group::Cymbals => {
                self.rides.choke();
                self.crashes.choke();
                self.chinas.choke();
                self.bells.choke();
            }
            Group::Hands => {
                self.claps.choke();
                for h in &mut self.hands {
                    h.choke();
                }
            }
        }
    }

    fn strike(&mut self, hit: Hit, vel: f32, pitch: f32, gain: f32, art: Articulation) {
        let rate = self.rate;
        let gain = if gain.is_finite() {
            gain.clamp(0.0, 16.0)
        } else {
            1.0
        };
        for stroke in [
            &mut self.kicks.stroke,
            &mut self.snares.stroke,
            &mut self.toms.stroke,
            &mut self.crashes.stroke,
        ] {
            *stroke = gain;
        }
        for stroke in [
            &mut self.hats.stroke,
            &mut self.open.stroke,
            &mut self.rides.stroke,
            &mut self.chinas.stroke,
            &mut self.bells.stroke,
            &mut self.claps.stroke,
        ] {
            *stroke = gain;
        }
        let pitch = if pitch.is_finite() && pitch > 0.0 {
            pitch.clamp(0.125, 8.0)
        } else {
            1.0
        };
        let pitch = (pitch
            * self
                .trims
                .tune
                .get(Group::of(hit).index())
                .copied()
                .unwrap_or(1.0))
        .clamp(0.125, 8.0);
        let vel = if vel.is_finite() {
            vel.clamp(0.0, 1.2)
        } else {
            0.0
        };
        let acoustic = self.kind.is_acoustic();
        let feel = KitFeel {
            wires: self.wires,
            age: self.age,
            low_clap: self.kind == KitKind::LowClap,
        };
        match hit {
            Hit::Kick => {
                let kick_tone = match self.kind {
                    KitKind::Storm => Some(STAGE_KICK),
                    KitKind::Tight => Some(TIGHT_KICK),
                    KitKind::Metal => Some(METAL_KICK),
                    KitKind::Garage => Some(GARAGE_KICK),
                    KitKind::Studio => Some(STUDIO_KICK),
                    KitKind::Tr808 | KitKind::Tr909 | KitKind::LowClap => None,
                };
                let base = match self.kind {
                    KitKind::Tr808 | KitKind::LowClap => 49.0,
                    KitKind::Tr909 => 52.0,
                    _ => kick_tone.map_or(48.0, |t| t.hz),
                };
                let tune = (base * pitch * self.kick_pitch).clamp(24.0, 300.0);
                // A kick still ringing is damped by the next (the beater
                // back on the head): strokes, not tails beating together.
                if acoustic {
                    self.kicks.choke();
                }
                if let Some(tone) = kick_tone {
                    let Some(k) = self.kicks.next() else { return };
                    if let Piece::Close(d) = k {
                        d.set(tone.tuned(tune));
                    }
                    k.hit(vel, tune, 1.0, art, feel);
                } else {
                    self.kicks.hit(vel, tune, 1.0, art, feel);
                }
            }
            Hit::Tom(f) => {
                let hz = (f * pitch).clamp(20.0, 2000.0);
                let Some(t) = self.toms.next() else { return };
                if let Piece::Drum(d) = t {
                    // A tom of the size that sounds this low, shaped per kit:
                    // stage/studio sing long; metal bends hard; garage booms wide; tight stays dry.
                    let tom = DrumTone::TOM;
                    let mut sized = tom.sized(tom.hz / hz).tuned(hz);
                    match self.kind {
                        KitKind::Storm => {
                            sized.ring *= 1.45;
                            sized.damp = 0.36;
                            sized.dull = 0.18;
                            sized.bend = 0.060;
                            sized.stick *= 1.5;
                            sized.press = 0.55;
                        }
                        KitKind::Tight => {
                            sized.ring *= 0.85;
                            sized.damp = 0.55;
                            sized.dull = 0.18;
                            sized.bend = 0.045;
                            sized.stick *= 1.9;
                            sized.knock = 2500.0;
                            sized.press = 0.65;
                        }
                        KitKind::Metal => {
                            sized.ring *= 1.15;
                            sized.damp = 0.42;
                            sized.dull = 0.12;
                            sized.bend = 0.068;
                            sized.stick *= 2.2;
                            sized.knock = 2700.0;
                            sized.press = 0.90;
                        }
                        KitKind::Garage => {
                            sized.ring *= 2.0;
                            sized.damp = 0.24;
                            sized.dull = 0.25;
                            sized.bend = 0.065;
                            sized.stick *= 1.3;
                            sized.knock = 1500.0;
                            sized.press = 0.60;
                        }
                        KitKind::Studio => {
                            sized.ring *= 1.60;
                            sized.damp = 0.30;
                            sized.dull = 0.28;
                            sized.bend = 0.050;
                            sized.stick *= 1.2;
                            sized.knock = 1700.0;
                            sized.press = 0.30;
                        }
                        KitKind::Tr808 | KitKind::Tr909 | KitKind::LowClap => {}
                    }
                    d.set(sized);
                }
                t.hit(vel, hz.clamp(40.0, 800.0), 1.0, art, feel);
                let turn = self.toms.turn;
                if let Some(p) = self.toms.pans.get_mut(turn) {
                    *p = tom_pan(f, acoustic);
                }
            }
            Hit::Snare | Hit::Ghost => {
                let vel = if hit == Hit::Ghost { vel * 0.5 } else { vel };
                let snare = match self.kind {
                    KitKind::Tight => TIGHT_SNARE,
                    KitKind::Metal => METAL_SNARE,
                    KitKind::Garage => GARAGE_SNARE,
                    KitKind::Studio => STUDIO_SNARE,
                    _ => STORM_SNARE,
                };
                let base = match self.kind {
                    KitKind::Tr808 | KitKind::LowClap => 180.0,
                    KitKind::Tr909 => 200.0,
                    _ => snare.hz,
                };
                let hz = (base * pitch).clamp(80.0, 900.0);
                let Some(s) = self.snares.next() else { return };
                if let Piece::Close(d) = s {
                    d.set(snare.tuned(hz));
                }
                s.hit(vel, hz, 1.0, art, feel);
            }
            Hit::Hat | Hit::OpenHat => {
                // When continuous pedal is active (>= 0), closed/open both route through
                // the continuous hi-hat physics; otherwise closed chokes open as usual.
                let target = if hit == Hit::Hat {
                    if self.pedal < 0.35 {
                        self.open.choke();
                    }
                    &mut self.hats
                } else {
                    &mut self.open
                };
                let Some(piece) = target.next() else { return };
                if self.pedal >= 0.0 {
                    let p = self.pedal.clamp(0.0, 1.0);
                    let d = 0.03 + 0.55 * p * p;
                    match piece {
                        Piece::Hat808(h) => {
                            h.decay = d;
                            h.long = d;
                        }
                        Piece::Hat909(h) => {
                            h.decay = d;
                            h.long = d;
                        }
                        _ => {}
                    }
                } else {
                    match piece {
                        Piece::Hat808(h) => {
                            h.decay = 0.09;
                            h.long = 0.7;
                        }
                        Piece::Hat909(h) => {
                            h.decay = 0.08;
                            h.long = 0.55;
                        }
                        _ => {}
                    }
                }
                piece.hit(vel, 1.0, pitch, art, feel);
            }
            Hit::Ride => self.rides.hit(vel, 1.0, pitch, art, feel),
            Hit::Crash => self.crashes.hit(vel, 1.0, pitch, art, feel),
            Hit::China => self.chinas.hit(vel, 1.0, pitch, art, feel),
            Hit::Cowbell | Hit::Agogo => {
                let kind = match hit {
                    Hit::Agogo => BellKind::Agogo,
                    _ => BellKind::Cowbell,
                };
                // (One bell is struck again where it rings: a second
                // stroke on a cowbell is that cowbell, not another.)
                self.bells.choke();
                let Some(b) = self.bells.next() else { return };
                match b {
                    Piece::Bell(b) => b.hit(kind, vel, pitch),
                    // (A drum machine has its one cowbell: an agogo on it is
                    // that cowbell a fifth up.)
                    other => {
                        let up = if kind == BellKind::Agogo { 1.5 } else { 1.0 };
                        other.hit(vel, 1.0, pitch * up, art, feel);
                    }
                }
            }
            Hit::Clap if !acoustic => self.claps.hit(vel, 1.0, pitch, art, feel),
            Hit::Clap | Hit::Timpani(_) => {
                self.hand = (self.hand + 1) % self.hands.len();
                let Some(h) = self.hands.get_mut(self.hand) else {
                    return;
                };
                h.on = true;
                h.age = 0;
                (h.vel, h.gain) = (vel, gain);
                h.fade = 1.0;
                h.fade_step = 0.0;
                let damp = if art.damp.is_finite() {
                    art.damp.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let bright = if art.bright.is_finite() {
                    art.bright.clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                let ring = if art.ring.is_finite() {
                    art.ring.clamp(0.25, 2.5)
                } else {
                    1.0
                };
                let attack = if art.attack.is_finite() {
                    art.attack.clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                let age = if feel.age.is_finite() {
                    feel.age.clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                let wires = feel.wires;
                let place_bias = if art.place.is_finite() && art.place >= 0.0 {
                    (art.place.clamp(0.0, 1.0) - 0.3) * 0.6
                } else {
                    0.0
                };
                let decay_scale = ring / (1.0 + 3.5 * damp);
                let default_hand =
                    art == Articulation::NONE && (wires - 1.0).abs() < 1e-4 && age.abs() < 1e-4;
                if let Hit::Timpani(f) = hit {
                    h.kind = HandKind::Timpani;
                    h.pan = -0.2;
                    h.freq = (f * pitch).clamp(32.0, 400.0);
                    if default_hand {
                        h.band = Svf::new(rate, 500.0, 0.8);
                        h.len = (sixty(1.6) * rate) as u32;
                        h.tail_decay = 1.6;
                        h.high_mix = 2.5;
                        h.overtone_level = 0.4;
                        h.overtone_ratio = 1.504;
                        h.burst_decay = 60.0;
                        h.tail_level = 0.3;
                        h.low_mix = 0.05;
                    } else {
                        let hi = (0.42 * rate).clamp(180.0, 2800.0);
                        let mallet_hz = (500.0
                            * 2f32.powf(
                                0.75 * bright - 0.45 * age + 0.30 * attack + 0.25 * place_bias,
                            ))
                        .clamp(180.0, hi);
                        let mallet_q = (0.8 + 0.35 * damp - 0.20 * bright).clamp(0.45, 2.0);
                        h.band = Svf::new(rate, mallet_hz, mallet_q);
                        h.tail_decay = (1.6 / decay_scale).clamp(0.9, 10.0);
                        h.high_mix =
                            (2.5 / decay_scale * (1.0 + 0.30 * age.max(0.0))).clamp(1.2, 16.0);
                        h.overtone_level = (0.4
                            * (1.0 + 0.65 * bright + 0.35 * (wires - 1.0) + 0.35 * place_bias
                                - 0.35 * age)
                            * (1.0 - 0.40 * damp))
                            .clamp(0.08, 0.95);
                        h.overtone_ratio =
                            (1.504 + 0.04 * age + 0.02 * (wires - 1.0)).clamp(1.42, 1.62);
                        h.burst_decay = (60.0
                            * 2f32.powf(0.55 * attack + 0.30 * damp - 0.30 * age))
                        .clamp(25.0, 140.0);
                        h.tail_level = (0.3
                            * (1.0 + 0.65 * bright + 0.45 * attack + 0.25 * (wires - 1.0)
                                - 0.30 * age))
                            .clamp(0.06, 0.85);
                        h.low_mix = (0.05 * (1.0 + 0.60 * attack + 0.50 * age)).clamp(0.01, 0.16);
                        h.len = (sixty(h.tail_decay) * rate).max(1.0) as u32;
                    }
                } else {
                    h.kind = HandKind::Clap;
                    h.pan = 0.05;
                    if default_hand {
                        h.band = Svf::new(rate, (1300.0 * pitch).clamp(200.0, 8000.0), 1.0);
                        h.len = (sixty(9.0) * rate) as u32;
                        h.burst_offsets = [0.0, 0.011, 0.022];
                        h.burst_decay = 90.0;
                        h.tail_decay = 9.0;
                        h.tail_level = 0.4;
                        h.low_mix = 0.0;
                        h.high_mix = 0.0;
                        h.overtone_level = 1.4;
                    } else {
                        let hi = (0.42 * rate).clamp(220.0, 8000.0);
                        let shift = 2f32
                            .powf(0.55 * bright - 0.45 * age + 0.25 * attack + 0.20 * place_bias);
                        let band_hz = (1300.0 * pitch * shift).clamp(220.0, hi);
                        let q = (1.0 + 0.50 * (1.0 - wires) + 0.45 * damp + 0.30 * age
                            - 0.25 * bright)
                            .clamp(0.45, 3.0);
                        h.band = Svf::new(rate, band_hz, q);
                        let spread = (0.011 * (0.45 + 0.55 * wires) * (1.0 - 0.30 * attack))
                            .clamp(0.004, 0.026);
                        h.burst_offsets = [0.0, spread, 2.0 * spread];
                        h.burst_decay = (90.0
                            * 2f32.powf(0.60 * attack + 0.35 * damp - 0.25 * age))
                        .clamp(35.0, 220.0);
                        h.tail_decay =
                            (9.0 / (decay_scale * (0.70 + 0.30 * wires))).clamp(2.5, 45.0);
                        h.tail_level =
                            (0.4 * (0.60 + 0.40 * wires) * (1.0 - 0.65 * damp) * ring.powf(0.25))
                                .clamp(0.06, 0.85);
                        let warm = (0.55 * age - 0.45 * bright).clamp(0.0, 1.0);
                        let crisp = (0.45 * bright - 0.35 * age + 0.25 * attack).clamp(0.0, 1.0);
                        h.low_mix = 0.42 * warm;
                        h.high_mix = 0.20 * crisp;
                        h.overtone_level =
                            1.4 * q.powf(0.35) / (1.0 + 0.45 * h.low_mix + 0.70 * h.high_mix);
                        h.len = ((2.0 * spread + sixty(h.tail_decay)) * rate).max(1.0) as u32;
                    }
                }
            }
        }
    }

    /// Drops queued hits and damps everything that rings: kicks, toms,
    /// snares, cymbals and hand drums (stop/seek).
    pub fn hush(&mut self) {
        self.queue.fill(None);
        self.kicks.choke();
        self.snares.choke();
        self.toms.choke();
        self.hats.choke();
        self.open.choke();
        self.rides.choke();
        self.crashes.choke();
        self.chinas.choke();
        self.bells.choke();
        self.claps.choke();
        for h in &mut self.hands {
            h.choke();
        }
    }

    pub fn run(&mut self) -> (f32, f32) {
        let groups = self.run_groups();
        groups
            .iter()
            .fold((0.0, 0.0), |(l, r), (a, b)| (l + a, r + b))
    }

    /// One sample of each [`Group`], left and right, in [`Group::ALL`]'s
    /// order: the kit's outputs.
    pub fn run_groups(&mut self) -> [(f32, f32); GROUPS] {
        let mut due = [None; QUEUE];
        for (q, d) in self.queue.iter_mut().zip(due.iter_mut()) {
            if let Some(item) = q {
                if item.wait <= 1 {
                    *d = q.take();
                } else {
                    item.wait -= 1;
                }
            }
        }
        for q in due.into_iter().flatten() {
            self.strike(q.hit, q.vel, q.pitch, q.gain, q.art);
        }
        let mut out = [(0.0f32, 0.0f32); GROUPS];
        let [kick, snare, hats, toms, cymbals, hands] = &mut out;
        if (self.overhead - self.overhead_cur).abs() > 1e-5 {
            self.overhead_cur += (self.overhead - self.overhead_cur) * 0.005;
        } else {
            self.overhead_cur = self.overhead;
        }
        let over = self.overhead_cur;
        self.kicks.run(&mut kick.0, &mut kick.1, over);
        self.snares.run(&mut snare.0, &mut snare.1, over);
        self.toms.run(&mut toms.0, &mut toms.1, over);
        self.hats.run(&mut hats.0, &mut hats.1, over);
        self.open.run(&mut hats.0, &mut hats.1, over);
        self.rides.run(&mut cymbals.0, &mut cymbals.1, over);
        self.crashes.run(&mut cymbals.0, &mut cymbals.1, over);
        self.chinas.run(&mut cymbals.0, &mut cymbals.1, over);
        self.bells.run(&mut cymbals.0, &mut cymbals.1, over);
        self.claps.run(&mut hands.0, &mut hands.1, over);
        let hand_trim = self
            .trims
            .level
            .get(Group::Hands.index())
            .copied()
            .unwrap_or(1.0);
        for h in self.hands.iter_mut().filter(|h| h.on) {
            let (gl, gr) = equal_power(h.pan);
            let y = h.run() * hand_trim * h.gain;
            hands.0 += y * gl;
            hands.1 += y * gr;
        }
        let level = self.level;
        if (self.drive - self.drive_cur).abs() > 1e-5 {
            self.drive_cur += (self.drive - self.drive_cur) * 0.005;
        } else {
            self.drive_cur = self.drive;
        }
        let drive = self.drive_cur;
        if drive > 1.0001 {
            let inv = 1.0 / soft(drive);
            out.map(|(l, r)| (soft(l * level * drive) * inv, soft(r * level * drive) * inv))
        } else {
            out.map(|(l, r)| (l * level, r * level))
        }
    }

    /// Each group's tuning (a ratio of its own) and level, from the next
    /// stroke for a tuning and the next sample for a level.
    pub fn trim(&mut self, trims: Trims) {
        self.trims = trims;
        let level = |g: Group| trims.level.get(g.index()).copied().unwrap_or(1.0);
        self.kicks.trim = level(Group::Kick);
        self.snares.trim = level(Group::Snare);
        (self.hats.trim, self.open.trim) = (level(Group::Hats), level(Group::Hats));
        self.toms.trim = level(Group::Toms);
        let c = level(Group::Cymbals);
        (self.rides.trim, self.crashes.trim, self.chinas.trim) = (c, c, c);
        self.bells.trim = c;
        self.claps.trim = level(Group::Hands);
    }

    /// Whether every piece has rung out and nothing waits: from here a
    /// sample is silence and changes nothing, until it is struck.
    pub fn quiet(&self) -> bool {
        self.queue.iter().all(Option::is_none)
            && self.hands.iter().all(|h| !h.on)
            && self.kicks.quiet()
            && self.snares.quiet()
            && self.toms.quiet()
            && self.hats.quiet()
            && self.open.quiet()
            && self.rides.quiet()
            && self.crashes.quiet()
            && self.chinas.quiet()
            && self.bells.quiet()
            && self.claps.quiet()
    }

    /// A copy whose lines overhead are empty: what [`Kit::restore`] puts
    /// one back to.
    pub fn template(&self) -> Kit {
        Kit {
            kicks: self.kicks.template(),
            snares: self.snares.template(),
            toms: self.toms.template(),
            hats: self.hats.template(),
            open: self.open.template(),
            rides: self.rides.template(),
            crashes: self.crashes.template(),
            chinas: self.chinas.template(),
            bells: self.bells.template(),
            claps: self.claps.template(),
            hands: self.hands,
            hand: self.hand,
            queue: self.queue,
            level: self.level,
            kick_pitch: self.kick_pitch,
            wires: self.wires,
            pedal: self.pedal,
            drive: self.drive,
            drive_cur: self.drive_cur,
            overhead: self.overhead,
            overhead_cur: self.overhead_cur,
            age: self.age,
            kind: self.kind,
            rate: self.rate,
            trims: self.trims,
        }
    }

    /// Back to `template`'s state ([`Kit::template`]) in place, allocating
    /// and freeing nothing.
    pub fn restore(&mut self, t: &Kit) {
        self.kicks.restore(&t.kicks);
        self.snares.restore(&t.snares);
        self.toms.restore(&t.toms);
        self.hats.restore(&t.hats);
        self.open.restore(&t.open);
        self.rides.restore(&t.rides);
        self.crashes.restore(&t.crashes);
        self.chinas.restore(&t.chinas);
        self.bells.restore(&t.bells);
        self.claps.restore(&t.claps);
        (self.hands, self.hand, self.queue) = (t.hands, t.hand, t.queue);
        (
            self.level,
            self.kick_pitch,
            self.wires,
            self.pedal,
            self.drive,
            self.drive_cur,
            self.overhead,
            self.overhead_cur,
            self.age,
        ) = (
            t.level,
            t.kick_pitch,
            t.wires,
            t.pedal,
            t.drive,
            t.drive_cur,
            t.overhead,
            t.overhead_cur,
            t.age,
        );
        self.trim(t.trims);
    }
}

// ---------------------------------------------------------------- bells

/// Which bell a kit's bell is struck as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BellKind {
    /// A cowbell at its mouth: open, a clank.
    Cowbell,
    /// An agogo's high bell: iron, rings longer.
    Agogo,
}

/// A struck bell: its modes ([`crate::instruments::modelled::COWBELL`],
/// [`crate::instruments::modelled::IRON_BELL`], the modelled bells' own), each a sine
/// falling away at its own rate, the strike's noise on its front, the
/// whole coming in over half a millisecond (no step).
#[derive(Clone, Copy, Debug)]
struct Bell {
    rate: f32,
    /// Each mode's phase and step (turns a sample), level and fall (a
    /// factor a sample).
    phase: [f32; 5],
    step: [f32; 5],
    amp: [f32; 5],
    fall: [f32; 5],
    /// The strike's noise: its source, level and fall.
    noise: White,
    hiss: f32,
    hiss_fall: f32,
    age: u32,
    attack: u32,
}

impl Bell {
    fn new(rate: f32, seed: u32) -> Bell {
        Bell {
            rate,
            phase: [0.0; 5],
            step: [0.0; 5],
            amp: [0.0; 5],
            fall: [0.0; 5],
            noise: White::new(seed),
            hiss: 0.0,
            hiss_fall: 0.0,
            age: 0,
            attack: ((0.000_7 * rate) as u32).max(1),
        }
    }

    /// Struck as `kind` at `vel`, `ratio` times its own pitch.
    fn hit(&mut self, kind: BellKind, vel: f32, ratio: f32) {
        // (The modelled bells': a cowbell's mouth at 560 Hz rings 0.35 s,
        // an agogo's high bell at 1.42 times 880 Hz 0.7 s.)
        let (modes, hz, t60) = match kind {
            BellKind::Cowbell => (crate::instruments::modelled::COWBELL, 560.0, 0.35),
            BellKind::Agogo => (crate::instruments::modelled::IRON_BELL, 880.0 * 1.42, 0.7),
        };
        let vel = vel.clamp(0.0, 1.2);
        for (i, (r, a)) in modes.iter().enumerate() {
            let f = hz * ratio * r;
            let t = t60 / (1.0 + i as f32 * 0.4);
            let (Some(p), Some(st), Some(am), Some(fa)) = (
                self.phase.get_mut(i),
                self.step.get_mut(i),
                self.amp.get_mut(i),
                self.fall.get_mut(i),
            ) else {
                continue;
            };
            *p = 0.0;
            *st = f / self.rate;
            // (A mode over the rate's reach is not sounded.)
            *am = if f < 0.45 * self.rate {
                a * vel * 0.7
            } else {
                0.0
            };
            *fa = 0.001f32.powf(1.0 / (t * self.rate).max(1.0));
        }
        self.hiss = 0.4 * 0.7 * vel;
        self.hiss_fall = 0.001f32.powf(1.0 / (0.004 * self.rate));
        self.age = 0;
    }

    /// A hand on it: it is gone in some 30 ms.
    fn choke(&mut self) {
        let quick = 0.001f32.powf(1.0 / (0.03 * self.rate));
        for f in &mut self.fall {
            *f = f.min(quick);
        }
        self.hiss_fall = self.hiss_fall.min(quick);
    }

    fn done(&self) -> bool {
        self.hiss < 1e-6 && self.amp.iter().all(|a| *a < 1e-6)
    }

    fn run(&mut self) -> f32 {
        if self.done() {
            return 0.0;
        }
        let mut y = 0.0;
        for i in 0..5 {
            let (Some(p), Some(st), Some(am), Some(fa)) = (
                self.phase.get_mut(i),
                self.step.get(i),
                self.amp.get_mut(i),
                self.fall.get(i),
            ) else {
                continue;
            };
            y += *am * (*p * std::f32::consts::TAU).sin();
            *p = (*p + st).fract();
            *am *= fa;
        }
        y += self.noise.sample() * self.hiss;
        self.hiss *= self.hiss_fall;
        let ramp = (self.age as f32 / self.attack as f32).min(1.0);
        self.age = self.age.saturating_add(1);
        y * ramp
    }
}

// ---------------------------------------------------------------- keys

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonoKind {
    /// A mono square lead with glide and vibrato.
    Square,
    /// A mono saw lead.
    Saw,
}

/// A monophonic synth lead: square or saw with a sub, glide, delayed
/// vibrato and a filter that opens on each note.
pub struct Mono {
    rate: f32,
    /// Its note's own pitch, as a ratio (1: as struck).
    pub push: f32,
    osc: Osc,
    sub: Osc,
    filter: Svf,
    freq: Smoother,
    glide_to: f32,
    amp: Smoother,
    target: f32,
    age: u32,
    hold: u32,
    vel: f32,
    pub level: f32,
}

impl Mono {
    pub fn new(rate: f32, kind: MonoKind) -> Mono {
        let rate = dsp::rate(rate);
        let wave = match kind {
            MonoKind::Saw => Wave::Saw,
            MonoKind::Square => Wave::Pulse(0.35),
        };
        Mono {
            rate,
            push: 1.0,
            osc: Osc::new(rate, wave),
            sub: Osc::new(rate, Wave::Square),
            filter: Svf::new(rate, 2000.0, 1.0),
            freq: Smoother::new(rate, 0.025, 440.0),
            glide_to: 440.0,
            amp: Smoother::new(rate, 0.006, 0.0),
            target: 0.0,
            age: 0,
            hold: 0,
            vel: 0.0,
            level: 0.16,
        }
    }

    /// A note held for `seconds`.
    /// A note at `midi`, held `seconds`: struck (at its pitch, its filter
    /// opening from the start), or slurred (`legato`: the pitch glides
    /// there from the sounding note, the filter's contour carries on).
    pub fn note(&mut self, midi: f32, vel: f32, seconds: f32, legato: bool) {
        // (Held, or let go this moment: the last note ended where this begins.)
        let slurred = legato && (self.target > 0.0 || self.amp.value() > 0.5);
        if !slurred {
            self.freq.set(hz(midi));
            self.age = 0;
        }
        self.glide_to = hz(midi);
        self.target = 1.0;
        self.vel = vel;
        self.hold = (seconds * self.rate) as u32;
    }

    /// The note just struck, as it is `age` samples in (a note entered
    /// late): sounding, its filter's contour that far on. (Struck afresh,
    /// at age 0, it rises through its smoother.)
    pub fn enter(&mut self, age: u64) {
        if age > 0 {
            self.age = u32::try_from(age).unwrap_or(u32::MAX);
            self.amp.set(self.target);
        }
    }

    /// Lets go of the sounding note without moving its pitch or filter.
    pub fn release(&mut self) {
        self.target = 0.0;
        self.hold = 0;
    }

    pub fn run(&mut self) -> f32 {
        let t = self.age as f32 / self.rate;
        self.age = self.age.saturating_add(1);
        if self.age > self.hold {
            self.target = 0.0;
        }
        let vib =
            1.0 + 0.006 * (t * 5.5 * std::f32::consts::TAU).sin() * (t * 3.0 - 0.4).clamp(0.0, 1.0);
        let f = self.freq.next(self.glide_to) * vib * self.push;
        let a = self.amp.next(self.target);
        let x = self.osc.next(f) + 0.4 * self.sub.next(f * 0.5);
        let cut = 1800.0 + 7500.0 * self.vel * (0.45 + 0.55 * fall(t, 4.0));
        self.filter.set(&[cut, 1.2]);
        self.filter.outputs(x).low * a * self.level
    }
}

// ---------------------------------------------------------------- pads

// ---------------------------------------------------------------- supersaw

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupersawKind {
    /// Bright wide seven-saw synth lead with fast attack.
    Lead,
    /// Wide lush seven-saw synth chord pad with warm breathing top.
    Pad,
}

/// One voice of a stereo supersaw bank: gate tracked separately from pitch
/// so MIDI note 0 can never stall release.
pub struct Supersaw {
    voice: DspSupersaw,
    gain: f32,
    active: bool,
    pub note: f32,
}

impl Supersaw {
    /// A voice whose saws start where `seed` says.
    pub fn new(rate: f32, kind: SupersawKind, seed: u32) -> Supersaw {
        let (voice, gain) = match kind {
            SupersawKind::Lead => (DspSupersaw::lead(rate, seed), 1.0),
            SupersawKind::Pad => (DspSupersaw::pad(rate, seed), 0.44),
        };
        Supersaw {
            voice,
            gain,
            active: false,
            note: 60.0,
        }
    }

    /// The note just struck, as it is `age` samples in.
    pub fn enter(&mut self, age: u64) {
        self.voice.enter(age);
    }

    pub fn note_on(&mut self, note: f32, vel: f32) {
        self.note = note;
        self.active = true;
        self.voice.note_on(note, vel);
    }

    /// Its note's own pitch, as a ratio (1: as struck).
    pub fn push(&mut self, ratio: f32) {
        self.voice.push = ratio;
    }

    /// Its saws' detune (cents), and set.
    pub fn spread(&self) -> f32 {
        self.voice.spread
    }

    pub fn set_spread(&mut self, cents: f32) {
        self.voice.spread = cents;
    }

    /// Turned from its own sound.
    pub fn wash(&mut self, to: dsp::Wash) {
        self.voice.wash(to);
    }

    pub fn note_off(&mut self) {
        if self.active {
            self.active = false;
            self.voice.note_off();
        }
    }

    pub fn active(&self) -> bool {
        self.active
    }

    pub fn done(&self) -> bool {
        !self.active && self.voice.done()
    }

    pub fn run(&mut self) -> (f32, f32) {
        if self.done() {
            return (0.0, 0.0);
        }
        let (l, r) = self.voice.run_stereo();
        (l * self.gain, r * self.gain)
    }
}
dsp::restore_fields!(Supersaw {
    voice,
    gain,
    active,
    note
});
dsp::restore_copy!(BassKind);
dsp::restore_copy!(MonoKind);
dsp::restore_copy!(SupersawKind);
dsp::restore_fields!(Bass {
    rate,
    kind,
    string,
    low,
    press,
    grit,
    drive,
    sine,
    saws,
    ladders,
    drives,
    under,
    freq,
    note,
    base,
    bend_to,
    bend_step,
    bend_left,
    age,
    amp,
    target,
    struck,
    level
});
dsp::restore_fields!(Mono {
    rate,
    push,
    osc,
    sub,
    filter,
    freq,
    glide_to,
    amp,
    target,
    age,
    hold,
    vel,
    level
});
