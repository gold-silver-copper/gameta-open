//! Drums: a punchy kick, a struck drum ([`Drum`]: a snare, a tom, a
//! marching drum: two heads on a shell, the stroke on the upper one and a
//! snare's wires on the lower), and two cymbals. [`Cymbal`] is six square
//! waves through a filter: the storm and tight kits' hats, ride and
//! crash. [`Metal`] is a plate with no pitch in it, of any kind and size,
//! brighter the harder it is struck: the modelled kits' cymbals (their
//! ride was a bell). Each is hit, then run until done. (The drum machines'
//! circuits are in [`crate::machine`].)

use crate::filter::Biquad;
use crate::modal::Modal;
use crate::noise::White;
use crate::osc::{sin_turns, square};
use crate::part::Part as _;
use crate::rest::fallen;
use crate::ring::Ring;
use crate::shape::soft;
use crate::unit;

/// The longest a drum's knob lets it ring, seconds, and the highest it
/// is tuned, Hz: a knob past either (or one that is no number) is held
/// there, so that every drum ends.
pub(crate) const LONGEST: f32 = 30.0;
const HIGHEST: f32 = 100_000.0;

/// A rate a voice can be made at (one that is no number, or under one, is
/// one sample a second: it sounds nothing worth hearing and breaks
/// nothing).
pub(crate) fn sane(rate: f32) -> f32 {
    if rate.is_finite() { rate.max(1.0) } else { 1.0 }
}

/// `x` held to `low..high`, and to `low` where that is no stretch (a
/// rate too low to carry anything) or `x` no number. (`clamp` passes
/// what is no number on.)
pub(crate) fn within(x: f32, low: f32, high: f32) -> f32 {
    x.max(low).min(high.max(low))
}

/// The per-sample multiplier that falls to 1/e in `seconds` (no more of
/// them than [`LONGEST`], and always a fall: what it is turned by ends).
pub(crate) fn fall(rate: f32, seconds: f32) -> f32 {
    (-1.0 / (within(seconds, 1e-4, LONGEST) * rate))
        .exp()
        .min(1.0 - f32::EPSILON)
}

/// Seconds a drum takes to fall 60 dB once a hand is on it ([`Kick::choke`],
/// [`Drum::choke`]): fast, and no step.
const CHOKED: f32 = 0.03;

/// A kick: a sine whose pitch drops fast from high above the note (the
/// punch), a short beater click, and a drive that thickens it. Tuned
/// 40–60 Hz it is a metal or 808 kick. (A tom is a [`Drum`]: a head does
/// not fall that far.)
///
/// Knobs (read at each hit): `tune` Hz, `punch` 0..1 (pitch drop depth),
/// `decay` seconds (to -60 dB), `click` 0..1, `drive` 0..1.
#[derive(Clone)]
pub struct Kick {
    rate: f32,
    phase: f32,
    sweep: f32,
    sweep_fall: f32,
    env: f32,
    env_fall: f32,
    click_env: f32,
    click_fall: f32,
    click_tone: Biquad,
    noise: White,
    vary: White,
    vel: f32,
    hit_gain: f32,
    tune_v: f32,
    pub tune: f32,
    pub punch: f32,
    pub decay: f32,
    pub click: f32,
    pub drive: f32,
}

impl Kick {
    pub fn new(rate: f32, seed: u32) -> Kick {
        let rate = sane(rate);
        Kick {
            rate,
            phase: 0.0,
            sweep: 0.0,
            sweep_fall: fall(rate, 0.025),
            env: 0.0,
            env_fall: 1.0,
            click_env: 0.0,
            click_fall: fall(rate, 0.005),
            click_tone: Biquad::bandpass(rate, 3500.0, 0.65),
            noise: White::new(seed),
            vary: White::new(seed.wrapping_mul(0x9E37_79B9).wrapping_add(0x4B1C_9D37)),
            vel: 0.0,
            hit_gain: 1.0,
            tune_v: 1.0,
            tune: 50.0,
            punch: 0.7,
            decay: 0.35,
            click: 0.6,
            drive: 0.4,
        }
    }

    /// Strikes at `vel` 0..1; harder hits punch further.
    pub fn hit(&mut self, vel: f32) {
        self.vel = unit(vel);
        let [lvl, pitch_v, swp_v, clk_v] = [(); 4].map(|()| self.vary.sample());
        self.hit_gain = if self.vel > 0.0 {
            1.0 + 0.09 * lvl
        } else {
            0.0
        };
        self.tune_v = 1.0 + 0.012 * pitch_v;
        self.sweep_fall = fall(self.rate, 0.025 * (1.0 + 0.12 * swp_v));
        self.phase = 0.0;
        self.sweep = 1.0;
        self.env = 1.0;
        self.env_fall = fall(self.rate, within(self.decay, 0.0, LONGEST) / 6.9);
        self.click_env = within(self.click, 0.0, 1.0) * (1.0 + 0.14 * clk_v);
        let click_hz = (3500.0 * (1.0 + 0.12 * clk_v)).min(self.rate * 0.45);
        self.click_tone = Biquad::bandpass(self.rate, click_hz, 0.65);
    }

    /// A hand on it: it rings out in a few hundredths of a second (the
    /// next hit rings as long as ever).
    pub fn choke(&mut self) {
        let fast = fall(self.rate, CHOKED / 6.9);
        self.env_fall = self.env_fall.min(fast);
    }

    pub fn done(&self) -> bool {
        self.env < 1e-4 && self.click_env < 1e-4
    }

    pub fn run(&mut self) -> f32 {
        if self.done() {
            return 0.0;
        }
        let depth = 1.0 + 7.0 * within(self.punch, 0.0, 1.0) * (0.6 + 0.4 * self.vel);
        let freq =
            within(self.tune, 0.0, HIGHEST) * self.tune_v * (1.0 + (depth - 1.0) * self.sweep);
        let body = sin_turns(self.phase) * self.env;
        self.phase = (self.phase + freq / self.rate).fract();
        self.sweep = fallen(self.sweep, self.sweep_fall);
        self.env *= self.env_fall;
        let click = self.click_tone.run(self.noise.sample()) * self.click_env * 5.0;
        self.click_env = fallen(self.click_env, self.click_fall);
        let drive = 1.0 + 4.0 * within(self.drive, 0.0, 1.0);
        let driven = soft(body * drive) / soft(drive);
        ((driven + soft(click) * 0.9) * self.hit_gain).clamp(-1.25, 1.25) * self.vel
    }
}

/// What a drum is: its head, what strikes it, and (a snare) its wires. The
/// named ones are the kits'; change the fields for another drum of the same
/// kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrumTone {
    /// Hz of the head's lowest mode at rest.
    pub hz: f32,
    /// Seconds the lowest mode takes to fall 60 dB.
    pub ring: f32,
    /// How much sooner each higher mode is gone: mode `k` (0 the lowest)
    /// falls in `ring / (1 + damp * k)`. A head with a pillow against it
    /// (a kick) 3, a tom 0.6.
    pub damp: f32,
    /// How fast the modes get weaker going up: mode `k` is struck
    /// `1 / (1 + dull * k)` as hard. A soft mallet's thud 1.5, a felt
    /// beater in the middle of a kick 1, a stick on a snare 0.45.
    pub dull: f32,
    /// How far a full stroke stretches the head: its pitch that part
    /// higher at the stroke's peak (0.04: four hundredths, two thirds of
    /// a semitone), and less as the head settles. A slack head stretches
    /// more than a tight one.
    pub bend: f32,
    /// Seconds the stick or beater stays on the head at a middling
    /// stroke: short is hard and bright (a stick 0.0006, a felt beater
    /// 0.003).
    pub contact: f32,
    /// The stroke's own sound (the stick's tick, the beater's click),
    /// against the head at 1, and the Hz it centres on.
    pub stick: f32,
    pub knock: f32,
    /// The wires under a snare, against the head at 1 (0: no wires), and
    /// the seconds they rattle on after a full stroke.
    pub wires: f32,
    pub rattle: f32,
    /// How far over its note a full stroke starts the head, as a part of
    /// the note (2: three times it), and the seconds that falls by 1/e
    /// in: a big slack head driven in by a beater is far sharp for the
    /// first few ms and at its note within twenty or so (a kick's punch;
    /// Plaits' analog bass drum's attack FM). None on any other drum.
    pub drop: f32,
    pub drop_time: f32,
    /// The beater's own click, against the head at 1: a step rung
    /// through a bright resonant filter (Plaits' synthetic bass drum
    /// click), no noise in it, so every stroke has the same edge. None
    /// for a stick.
    pub beater: f32,
    /// How hard it is driven into its microphone's amplifier: the peak of a
    /// full stroke pressed into what rings after it (a soft one hardly: a
    /// ghost note stays one). 0: not at all.
    pub press: f32,
    /// How much the head underneath and the closed air in the shell answer
    /// the struck head: 1 for a two-headed drum, 0 for one head open at the
    /// back (a frame drum).
    pub under: f32,
    /// Where the stroke lands, from the middle of the head (0) to its rim
    /// (1).
    pub place: f32,
}

impl DrumTone {
    /// A 14 inch snare tuned in the middle.
    pub const SNARE: DrumTone = DrumTone {
        hz: 190.0,
        ring: 0.34,
        damp: 0.45,
        dull: 0.5,
        bend: 0.015,
        contact: 0.0006,
        stick: 0.65,
        knock: 2400.0,
        wires: 1.0,
        rattle: 0.19,
        drop: 0.0,
        drop_time: 0.01,
        beater: 0.0,
        press: 0.0,
        under: 1.0,
        place: LANDS,
    };
    /// A 12 inch rack tom.
    pub const TOM: DrumTone = DrumTone {
        hz: 120.0,
        ring: 0.9,
        damp: 0.6,
        dull: 0.4,
        bend: 0.055,
        contact: 0.0009,
        stick: 0.45,
        knock: 1800.0,
        wires: 0.0,
        rattle: 0.0,
        drop: 0.0,
        drop_time: 0.01,
        beater: 0.0,
        press: 0.0,
        under: 1.0,
        place: LANDS,
    };
    /// A 22 inch kick with a pillow in it, under a felt beater.
    pub const KICK: DrumTone = DrumTone {
        hz: 56.0,
        ring: 0.42,
        damp: 3.0,
        dull: 1.0,
        bend: 0.06,
        contact: 0.0018,
        stick: 1.6,
        knock: 3400.0,
        wires: 0.0,
        rattle: 0.0,
        drop: 2.0,
        drop_time: 0.006,
        beater: 1.0,
        press: 0.0,
        under: 1.0,
        place: LANDS,
    };

    /// The same drum with its head tuned to `hz` (one that is no pitch
    /// leaves it as it is).
    pub fn tuned(self, hz: f32) -> DrumTone {
        if hz.is_finite() && hz > 0.0 {
            DrumTone { hz, ..self }
        } else {
            self
        }
    }

    /// The same kind of drum `by` times the size (held to 0.25 to 4; a
    /// size that is no number is the drum as it is): a bigger head is
    /// lower and rings longer (a 16 inch floor tom is `TOM.sized(1.33)`).
    pub fn sized(self, by: f32) -> DrumTone {
        let by = if by.is_finite() {
            by.clamp(0.25, 4.0)
        } else {
            1.0
        };
        DrumTone {
            hz: self.hz / by,
            ring: self.ring * by.sqrt(),
            ..self
        }
    }

    /// The same drum with every knob a number and in reach (a drum that
    /// can be built is left as it is).
    fn held(self) -> DrumTone {
        DrumTone {
            hz: within(self.hz, 0.0, HIGHEST),
            ring: within(self.ring, 0.0, LONGEST),
            damp: within(self.damp, 0.0, 100.0),
            dull: within(self.dull, 0.0, 100.0),
            bend: within(self.bend, 0.0, 0.5),
            contact: within(self.contact, 0.0, 1.0),
            stick: within(self.stick, 0.0, 8.0),
            knock: within(self.knock, 0.0, HIGHEST),
            wires: within(self.wires, 0.0, 8.0),
            rattle: within(self.rattle, 0.0, LONGEST),
            drop: within(self.drop, 0.0, 4.0),
            drop_time: within(self.drop_time, 1e-4, 1.0),
            beater: within(self.beater, 0.0, 8.0),
            press: within(self.press, 0.0, 8.0),
            under: within(self.under, 0.0, 2.0),
            place: within(self.place, 0.0, 1.0),
        }
    }
}

/// The modes of a stretched round membrane against its lowest: the zeros
/// of the Bessel functions, no two in a whole-number ratio (Fletcher and
/// Rossing, The Physics of Musical Instruments, 18.1), which is why a
/// drum has a thump and no clear note.
pub const MEMBRANE: [f32; 10] = [
    1.0, 1.594, 2.136, 2.296, 2.653, 2.918, 3.156, 3.501, 3.600, 4.060,
];

/// How many still lines cross the head's middle in each of those modes
/// (the order of its Bessel function): none, and the middle of the head
/// moves most; any, and it does not move at all.
const ACROSS: [u8; 10] = [0, 1, 2, 0, 3, 1, 4, 2, 0, 3];

/// The most a Bessel function of each of those orders swings: a mode
/// struck where it moves most is struck 1.
const MOST: [f64; 6] = [1.0, 0.5819, 0.4865, 0.4344, 0.3997, 0.3746];

/// The first zero of the Bessel function of order none: the rim, for the
/// lowest mode.
const RIM: f64 = 2.404_826;

/// The Bessel function of the first kind of `order` at `x` (up to 10 or
/// so), by its power series.
fn bessel(order: u8, x: f64) -> f64 {
    let half = 0.5 * x;
    let mut term = 1.0;
    for k in 1..=order {
        term *= half / f64::from(k);
    }
    let mut sum = term;
    for k in 1..28u8 {
        term *= -half * half / (f64::from(k) * f64::from(k + order));
        sum += term;
    }
    sum
}

/// How hard a stroke `at` (0 the middle of the head, 1 its rim) strikes
/// mode `k` of [`MEMBRANE`], against a stroke where that mode moves most:
/// the mode's own shape there. In the middle only the modes with no line
/// across ring (a thud with a pitch); off it the others come in (the
/// same weighting by place as Rings' resonator, MIT, on a string's
/// cosines: here on a membrane's Bessel functions).
fn struck_at(k: usize, at: f64) -> f32 {
    let order = ACROSS.get(k).copied().unwrap_or(0);
    let ratio = f64::from(MEMBRANE.get(k).copied().unwrap_or(1.0));
    let most = MOST.get(usize::from(order)).copied().unwrap_or(1.0);
    (bessel(order, RIM * ratio * at.clamp(0.0, 1.0)) / most) as f32
}

/// What a drum's sound is turned down by, so that its loudest stroke has
/// room.
const HEADROOM: f32 = 0.4;

/// Samples between two readings of how far the head is stretched, and
/// while a kick's head still falls to its note.
const STRETCH_EVERY: u32 = 16;
const DROP_EVERY: u32 = 4;

/// The beater's click: the seconds its step falls in, the Hz and the
/// resonance of the filter it rings (Plaits' click: 5 kHz, Q 2), and how
/// loud it is against the head.
const BEAT_STEP: f32 = 0.0005;
const BEAT_HZ: f32 = 5000.0;
const BEAT_Q: f32 = 2.0;
const BEAT_LEVEL: f32 = 1.0;

/// Where a stroke lands, from the middle of the head (0) to its rim (1),
/// and how far from there one stroke lands from the next.
const LANDS: f32 = 0.3;
const SCATTER: f32 = 0.11;
/// How far one stroke's pitch is from the next (the stick lands on a
/// little more or less of the head's tension), and its time on the head.
const DRIFT: f32 = 0.005;
const GRIP: f32 = 0.18;

/// The head under the drum against the one struck: tuned this much
/// higher, rung through the air in the shell this hard, and ringing
/// this much of the struck head's time.
const UNDER: f32 = 1.04;
const THROUGH: f32 = 0.012;
const UNDER_RING: f32 = 0.8;
/// The air in the shell, pumped by both heads: below the head's note
/// (the thump under it), and soon gone.
const AIR: f32 = 0.62;
const AIR_THROUGH: f32 = 0.1;
const AIR_RING: f32 = 0.3;
/// How much of the struck head's push the head under it has at once,
/// before it rings: the air between them is stiff.
const PUSHED: f32 = 0.5;

/// How hard the wires are thrown at their loudest, how loud they are
/// then, and the band they rattle in, Hz (Bilbao 2012 & CrocellKit/MuldjordKit3
/// snare spectra: wire rattle centers 700 Hz–5.8 kHz, avoiding >6 kHz hiss).
const WIRE_THROW: f32 = 1.6;
const WIRE_LEVEL: f32 = 1.95;
const WIRE_BAND: (f32, f32) = (700.0, 5800.0);
/// Cavity-transit + lower-head lift time for snare wires (seconds, Bilbao 2012).
const WIRE_LIFT: f32 = 0.0018;

/// The pair of microphones over the kit: samples kept for the way there,
/// the seconds to the nearer and how much longer to the further for a
/// drum off to one side, and how loud the pair is against the close one.
const WAY: usize = 256;
const OVER: (f32, f32) = (0.0013, 0.0005);
const OVER_LEVEL: f32 = 0.3;

/// A struck drum: a snare, a tom, a kick, a marching drum. The head is the
/// modes of a round membrane ([`MEMBRANE`]), each rung by the stroke as
/// far as it moves where the stick lands, and falling on its own, the
/// high ones first. Under it is the second head, tuned a little higher
/// and rung by the first through the air in the shell (the two beat, so
/// the drum swells and its pitch leans as it rings), and that air's own
/// low mode. Nothing sweeps its pitch far (but a kick's, for its first
/// ms: [`DrumTone::drop`]): a head pushed in by a stroke is
/// stretched, so tighter, so for as long as it moves far it sounds a
/// little sharp (a few hundredths at most, and a soft stroke hardly at
/// all), read here from how far the modes swing (Fletcher and Rossing
/// 18.2; Dahl, "Spectral changes in the tom-tom related to striking
/// force", TMH-QPSR 38, 1997). The stick or beater is on the head a
/// moment, longer for a soft stroke, and a hard one reaches further up
/// the modes and makes more of its own short, brighter sound (so a soft
/// stroke is duller, not only quieter). A snare's wires lie on the head
/// underneath: it throws them for as long as it moves, the harder the
/// further, and they slap back at it and rattle on (Rossing, Bork, Zhao
/// and Fystrom, "Acoustics of snare drums", JASA 92, 1992). No two
/// strokes are alike: each lands a little off the last, on a little more
/// or less tension, for a little longer (the same strokes on the same
/// seed are the same sound).
#[derive(Clone, Debug)]
pub struct Drum {
    rate: f32,
    tone: DrumTone,
    head: Modal<10>,
    /// The head underneath (three modes) and the air in the shell.
    under: Modal<4>,
    /// What an unbent stroke of force 1 swings the modes to, together.
    full: f32,
    /// Samples the stick has been on the head, and stays.
    age: u32,
    contact: f32,
    until: u32,
    tick: f32,
    tick_fall: f32,
    wires: f32,
    wires_fall: f32,
    wire_lift: f32,
    wire_rise: f32,
    /// How far over its note the head still is from the stroke
    /// ([`DrumTone::drop`]), and what that falls by a sample.
    dropped: f32,
    drop_fall: f32,
    /// The beater's click: the step it rings, what that falls by a
    /// sample, and the filter it rings.
    beat: f32,
    beat_fall: f32,
    beat_tone: Biquad,
    /// Subtle beater-against-head air puff on acoustic kicks.
    puff: f32,
    puff_fall: f32,
    puff_tone: Biquad,
    knock: Biquad,
    wire_tone: [Biquad; 2],
    noise: White,
    /// What makes one stroke unlike the last.
    vary: White,
    vel: f32,
    /// Per-stroke micro-level scatter around unity (~±1 dB, zero when silent).
    hit_gain: f32,
    /// Per-stroke rimshot edge boost (active when struck near rim).
    rim_boost: f32,
    /// How far the modes swing, smoothed modal energy (Avanzini/Marogna/Bank
    /// 2012 tension modulation), and how far the head is bent for it, as
    /// last read; and whether it has rung out (nothing is worked out for
    /// a drum that has, until it is struck).
    swung: f32,
    energy: f32,
    energy_fall: f32,
    bent: f32,
    idle: bool,
    /// Expressive stroke overrides (defaults preserve the drum's own sound):
    /// strike place (`None` = natural `LANDS`, `Some(0..1)` center to rim),
    /// head damping `0..1`, stick/beater hardness `-1..1`, wire tension `0..2`,
    /// and ring multiplier `0.25..2.5`.
    pub place: Option<f32>,
    pub damp: f32,
    pub bright: f32,
    pub wires_scale: f32,
    pub ring_scale: f32,
    pub wear: f32,
    pub attack: f32,
    /// The way to the microphones overhead ([`Drum::run_stereo`]): what
    /// is on it, where it is written next, and the air it crosses to
    /// each.
    way: Ring<f32>,
    over: [Biquad; 2],
}

/// `hz` held to what `rate` carries (a rate that carries nothing: 1 Hz).
fn carried(rate: f32, hz: f32) -> f32 {
    let top = 0.45 * rate;
    if top > 1.0 && hz.is_finite() {
        hz.clamp(top.min(20.0), top)
    } else {
        1.0
    }
}

impl Drum {
    /// A drum at `rate` samples a second (a rate that is no number, or
    /// under one, is one sample a second: it sounds nothing worth hearing
    /// and breaks nothing).
    pub fn new(rate: f32, seed: u32, tone: DrumTone) -> Drum {
        Drum::around(rate, seed, tone, Ring::new(WAY))
    }

    /// Another drum in this one's place, as [`Drum::new`] makes it, keeping
    /// this one's way overhead (emptied): a stroke on a new drum allocates
    /// nothing.
    pub fn renew(&mut self, seed: u32, tone: DrumTone) {
        let mut way = std::mem::take(&mut self.way);
        way.clear();
        *self = Drum::around(self.rate, seed, tone, way);
    }

    /// A copy of it with an empty way overhead: a template to restore one
    /// like it from ([`Drum::restore`]), cloned without allocating.
    pub fn template(&self) -> Drum {
        Drum {
            way: Ring::default(),
            ..self.clone()
        }
    }

    /// Back to `template`'s state ([`Drum::template`]), keeping its own way
    /// overhead, emptied: allocates and frees nothing.
    pub fn restore(&mut self, template: &Drum) {
        let mut way = std::mem::take(&mut self.way);
        way.clear();
        *self = Drum {
            way,
            ..template.clone()
        };
    }

    /// A drum built around `way`, the line to the microphones overhead.
    fn around(rate: f32, seed: u32, tone: DrumTone, way: Ring<f32>) -> Drum {
        let (rate, tone) = (sane(rate), tone.held());
        Drum {
            rate,
            tone,
            head: Modal::new(rate, [(0.0, 0.1, 0.0); 10]),
            under: Modal::new(rate, [(0.0, 0.1, 0.0); 4]),
            full: 1.0,
            age: u32::MAX,
            contact: 0.001,
            until: 0,
            tick: 0.0,
            tick_fall: fall(rate, 0.004),
            wires: 0.0,
            wires_fall: 1.0,
            wire_lift: 0.0,
            wire_rise: fall(rate, WIRE_LIFT),
            dropped: 0.0,
            drop_fall: 1.0,
            beat: 0.0,
            beat_fall: fall(rate, BEAT_STEP),
            beat_tone: Biquad::lowpass(rate, carried(rate, BEAT_HZ), BEAT_Q),
            puff: 0.0,
            puff_fall: fall(rate, 0.022),
            puff_tone: Biquad::bandpass(rate, carried(rate, 210.0), 1.1),
            knock: Biquad::bandpass(rate, carried(rate, tone.knock), 0.8),
            wire_tone: [
                Biquad::highpass(rate, carried(rate, WIRE_BAND.0), 0.7),
                Biquad::lowpass(rate, carried(rate, WIRE_BAND.1), 0.7),
            ],
            noise: White::new(seed),
            vary: White::new(seed.wrapping_mul(0x9E37_79B9).wrapping_add(0x7F4A_7C15)),
            vel: 0.0,
            hit_gain: 1.0,
            rim_boost: 0.0,
            swung: 0.0,
            energy: 0.0,
            energy_fall: fall(rate, 0.012 / STRETCH_EVERY as f32),
            bent: 1.0,
            idle: true,
            place: None,
            damp: 0.0,
            bright: 0.0,
            wires_scale: 1.0,
            ring_scale: 1.0,
            wear: 0.0,
            attack: 0.0,
            way,
            over: [
                Biquad::allpass(rate, carried(rate, 900.0), 0.7),
                Biquad::allpass(rate, carried(rate, 1700.0), 0.7),
            ],
        }
    }

    /// Another drum from the next stroke on. (A head still ringing when
    /// it is struck as another drum rings on as that drum: the storm
    /// kit's three toms are each the size the last stroke asked.)
    pub fn set(&mut self, tone: DrumTone) {
        self.tone = tone.held();
    }

    pub fn tone(&self) -> DrumTone {
        self.tone
    }

    /// Strikes at `vel` 0..1.
    pub fn hit(&mut self, vel: f32) {
        let vel = unit(vel);
        let t = self.tone;
        if self.idle {
            self.head.silence();
            self.under.silence();
            self.wires = 0.0;
            self.wire_lift = 0.0;
            self.energy = 0.0;
        }
        self.idle = false;
        self.vel = vel;
        // This stroke against the last: where it lands, the pitch it
        // finds there, how long the stick stays, and subtle brightness/level life.
        let [drift, scatter, grip, tint, lvl] = [(); 5].map(|()| self.vary.sample());
        let is_kick = t.beater > 0.0 || t.drop > 0.0;
        let [tension_v, bury_v, place_v] = if is_kick {
            [(); 3].map(|()| self.vary.sample())
        } else {
            [0.0; 3]
        };
        let damp_ctl = within(self.damp, 0.0, 1.0);
        let bright_ctl = within(self.bright, -1.0, 1.0);
        let ring_ctl = within(self.ring_scale, 0.25, 2.5);
        let age_ctl = within(self.wear, -1.0, 1.0);
        let attack_ctl = within(self.attack, -1.0, 1.0);
        self.hit_gain = if vel > 0.0 { 1.0 + 0.11 * lvl } else { 0.0 };
        // Acoustic kicks breathe in settled head tension (±1.7%, inside ±3% law),
        // beater place, initial tension jump, and foot bury/rebound damping.
        let drift_amt = if is_kick { 0.017 } else { DRIFT };
        let hz = t.hz.max(1.0) * (1.0 + drift_amt * drift);
        let base_place = self.place.map_or(t.place, |p| within(p, 0.0, 1.0));
        let place_scatter = if is_kick {
            0.12 * place_v
        } else {
            SCATTER * scatter
        };
        let at_f32 = (base_place + place_scatter).clamp(0.02, 0.96);
        let at = f64::from(at_f32);
        // Rimshot / edge articulation when struck near the hoop.
        self.rim_boost = ((at_f32 - 0.58) / 0.38).clamp(0.0, 1.0);
        // A harder stroke (or harder stick via `bright`) is off the head sooner,
        // rings more of the modes above the lowest, and its own sound is brighter.
        let bright_scale = 2.0f32.powf(-0.65 * bright_ctl + 0.55 * age_ctl);
        let dull = (t.dull.max(0.0)
            * (1.5 - 0.7 * vel)
            * (1.0 + 0.12 * grip)
            * bright_scale
            * (1.0 - 0.45 * self.rim_boost))
            .max(0.0);
        let knock_mult = 2.0f32.powf(0.45 * bright_ctl - 0.35 * age_ctl + 0.30 * attack_ctl)
            * (1.0 + 0.35 * self.rim_boost);
        let knock_var = if is_kick { 0.22 * place_v } else { 0.14 * tint };
        let knock = carried(
            self.rate,
            t.knock * (0.7 + 0.5 * vel) * (1.0 + knock_var) * knock_mult,
        );
        self.knock = Biquad::bandpass(self.rate, knock, 0.8 + 0.4 * self.rim_boost);
        // Head ring & modal damping modulated by muffling (`damp`), `ring_scale`,
        // and kick beater bury/rebound life (lowest-mode ring stays steady so tail
        // length is consistent across strokes while upper-mode damping varies freely).
        let ring_base = t.ring.max(0.01) * ring_ctl / (1.0 + 4.5 * damp_ctl);
        let damp_base = (t.damp.max(0.0) + 2.2 * damp_ctl) * (1.0 + 0.28 * bury_v);
        // (What still rings of the stroke before rings on.)
        let mut full = 0.0;
        for (k, ratio) in MEMBRANE.into_iter().enumerate() {
            let above = k as f32;
            let rim_lift = if k >= 2 {
                1.0 + 0.65 * self.rim_boost
            } else {
                1.0
            };
            let amp = struck_at(k, at) * rim_lift / (1.0 + dull * above);
            let ring = (ring_base / (1.0 + damp_base * above)).max(0.005);
            self.head.set(k, hz * ratio, ring, amp);
            full += amp.abs();
        }
        self.full = full;
        // The head underneath answers the one struck most where their
        // pitches are close: each of its modes is rung by as much of a
        // turn as it makes a sample, so as hard at any rate. Zero on a
        // single-headed drum open at the back.
        let turn = std::f32::consts::TAU / self.rate;
        let under = within(t.under, 0.0, 2.0);
        let under_ratio = UNDER * (1.0 + 0.028 * tension_v);
        for (k, ratio) in MEMBRANE.into_iter().take(3).enumerate() {
            let above = k as f32;
            let pitch = hz * ratio * under_ratio;
            let ring = (UNDER_RING * ring_base / (1.0 + damp_base * above)).max(0.005);
            self.under.set(
                k,
                pitch,
                ring,
                under * THROUGH * turn * pitch / (1.0 + above),
            );
        }
        let air = hz * AIR;
        self.under.set(
            3,
            air,
            (AIR_RING * ring_base).max(0.005),
            under * AIR_THROUGH * turn * air,
        );
        self.age = 0;
        self.until = 0;
        // A soft stroke stays on the head longer; none longer than half
        // a swing of the lowest mode, when the head throws the stick off
        // (a push as long as the swing itself would sound nothing).
        let longest = 0.5 / hz;
        let grip_amt = if is_kick { 0.24 * bury_v } else { GRIP * grip };
        let stays = t.contact.max(1e-4)
            * (1.5 - 0.9 * vel)
            * (1.0 + grip_amt)
            * 2.0f32.powf(-0.45 * bright_ctl + 0.35 * age_ctl - 0.55 * attack_ctl);
        self.contact = within(stays, 1e-4, longest);
        self.tick = vel
            * (0.4 + 0.6 * vel)
            * (1.0 + 0.45 * self.rim_boost)
            * (1.0 + 0.25 * bright_ctl).max(0.35)
            * 2.0f32.powf(0.85 * attack_ctl - 0.25 * age_ctl);
        // A kick: its head driven sharp by initial beater impact tension,
        // and its beater's click (varying per stroke in beater place & foot tension).
        let drop_var = 1.0
            + if is_kick {
                0.34 * tension_v
            } else {
                0.12 * tint
            };
        let drop_time_var =
            (1.0 + if is_kick { 0.22 * bury_v } else { 0.12 * grip }).clamp(0.70, 1.22);
        self.dropped = t.drop * (0.4 + 0.6 * vel) * drop_var;
        self.drop_fall = fall(self.rate, t.drop_time * drop_time_var);
        self.beat = if t.beater > 0.0 {
            vel * (1.0 + 0.24 * place_v)
                * (1.0 + 0.35 * bright_ctl).max(0.2)
                * 2.0f32.powf(0.85 * attack_ctl - 0.20 * age_ctl)
        } else {
            0.0
        };
        let bright = carried(
            self.rate,
            BEAT_HZ
                * (0.75 + 0.35 * vel)
                * (1.0 + if is_kick { 0.24 * place_v } else { 0.12 * grip })
                * 2.0f32.powf(0.45 * bright_ctl),
        );
        self.beat_tone = Biquad::lowpass(self.rate, bright, BEAT_Q);
        // Acoustic beater-head chest air thump (120-340 Hz, kicks only): gives
        // real shell/port chest weight and genuine per-stroke waveform life.
        self.puff = if t.beater > 0.0 && t.stick > 0.0 {
            vel * (0.5 + 0.5 * vel) * (1.0 + 0.28 * tension_v)
        } else {
            0.0
        };
        let puff_hz = carried(self.rate, 210.0 * (1.0 + 0.35 * place_v));
        self.puff_tone = Biquad::bandpass(self.rate, puff_hz, 1.1);
        // Softer strokes throw the wires less far: they settle sooner.
        let rattle_len = t.rattle.max(0.01) * ring_ctl * (1.0 + 0.25 * age_ctl).max(0.5)
            / (1.0 + 2.5 * damp_ctl);
        self.wires_fall = fall(self.rate, rattle_len * (0.5 + 0.5 * vel) / 6.9);
    }

    /// How far the modes swing now, against a full stroke's.
    fn swing(&self) -> f32 {
        self.head.level() / self.full.max(1e-6)
    }

    /// A hand on the head: it, the head under it and the wires ring out
    /// in a few hundredths of a second (the next stroke rings as long as
    /// ever).
    pub fn choke(&mut self) {
        self.head.damp(CHOKED);
        self.under.damp(CHOKED);
        self.wires_fall = self.wires_fall.min(fall(self.rate, CHOKED / 6.9));
    }

    /// Whether it has rung out (read every few samples as it rings).
    pub fn done(&self) -> bool {
        self.idle
    }

    pub fn run(&mut self) -> f32 {
        if self.idle {
            return 0.0;
        }
        let t = self.tone;
        // The stick on the head: a push that rises and lets go.
        let at = self.age as f32 / self.rate;
        let push = if at < self.contact {
            let x = at / self.contact;
            (1.0 - (std::f32::consts::TAU * x).cos()) / (self.contact * self.rate)
        } else {
            0.0
        };
        self.age = self.age.saturating_add(1);
        // The heads, as tight as they are stretched (read more often
        // while a kick's head falls to its note).
        if self.until == 0 {
            self.until = if self.dropped > 0.0 {
                DROP_EVERY
            } else {
                STRETCH_EVERY
            };
            self.swung = self.swing();
            let struck = self.age as f32 > self.contact * self.rate;
            let still = self.swung < 1e-4 && self.under.level() < 1e-4;
            if struck
                && still
                && self.tick < 1e-4
                && self.wires < 1e-4
                && self.beat < 1e-4
                && self.puff < 1e-4
            {
                self.idle = true;
                return 0.0;
            }
            let swing = self.swung.min(1.5);
            let e_now = swing * swing;
            // Energy-proportional quasistatic tension modulation (Avanzini,
            // Marogna & Bank 2012): fast rise on impact, smooth exponential settle.
            self.energy = if e_now > self.energy {
                e_now
            } else {
                self.energy * self.energy_fall + e_now * (1.0 - self.energy_fall)
            };
            let most = (1.0 + t.bend.clamp(0.0, 0.5)).powi(2) - 1.0;
            let bent = (1.0 + most * self.energy).sqrt() * (1.0 + self.dropped);
            // (Once the head has settled to within a ten-thousandth of
            // where it was last set, it is left as it is.)
            if (bent - self.bent).abs() > 1e-4 {
                self.bent = bent;
                self.head.bend(bent);
                self.under.bend(bent);
            }
        }
        self.until -= 1;
        self.dropped = fallen(self.dropped, self.drop_fall);
        if self.dropped < 1e-3 {
            self.dropped = 0.0;
        }
        let white = self.noise.sample();
        let full = self.full.max(1e-6);
        let struck = self.head.run(push * self.vel) / full;
        // The head underneath: pushed by the air at once, then ringing.
        let rung = self.under.run(struck);
        let below = PUSHED * struck + rung;
        let head = (struck + rung) * full.sqrt();
        // The stroke's own sound (softly bounded so random noise spikes
        // keep stroke-to-stroke loudness and headroom steady).
        let stick = soft(self.knock.run(white) * 2.5) * 0.56 * self.tick * t.stick;
        self.tick = fallen(self.tick, self.tick_fall);
        // The beater's click: a step, high-passed (it falls at once) and
        // rung through a bright resonant low-pass, plus subtle air puff on impact.
        let beat = if self.beat > 0.0 || self.puff > 0.0 {
            let x = if self.beat > 0.0 {
                let b = self.beat_tone.run(self.beat) * t.beater * BEAT_LEVEL;
                self.beat = fallen(self.beat, self.beat_fall);
                b
            } else {
                0.0
            };
            let p = if self.puff > 0.0 {
                // Rate-independent bandwidth gain for ~210 Hz Q=1.1 chest-air bandpass.
                let norm = (self.rate / 420.0).max(1.0).sqrt();
                let pf = soft(self.puff_tone.run(white) * norm * 0.75) * self.puff * 0.85;
                self.puff = fallen(self.puff, self.puff_fall);
                pf
            } else {
                0.0
            };
            x + p
        } else {
            0.0
        };
        // The wires: thrown as far as the head under them moves, blooming
        // over ~1.8 ms cavity/snare-head transit (Bilbao 2012), slack and
        // rattling on as it stills.
        let wire_amt = t.wires * within(self.wires_scale, 0.0, 2.0);
        let wires = if wire_amt > 0.0 {
            let mut w = white;
            for f in &mut self.wire_tone {
                w = f.run(w);
            }
            let reach = (4.0 * below.abs()).min(self.vel);
            self.wires = fallen(self.wires, self.wires_fall).max(reach);
            self.wire_lift = self.wire_lift * self.wire_rise + self.wires * (1.0 - self.wire_rise);
            // (Thrown by the root of its cube, and flattened as it is
            // thrown harder: as loud against the head from a ghost note
            // to a full stroke.)
            let thrown = self.wire_lift * self.wire_lift.sqrt();
            let loud = soft(WIRE_THROW * wire_amt * thrown) / soft(WIRE_THROW);
            let slap = 0.6 + 0.4 * (below / self.wires.max(1e-6)).clamp(-1.0, 1.0);
            w * loud * slap * WIRE_LEVEL
        } else {
            self.wires = 0.0;
            self.wire_lift = 0.0;
            0.0
        };
        // (A full stroke of any of the named drums stays under full scale,
        // where nothing is bent: a drum is not an amplifier.)
        soft(
            (head + stick + wires + beat)
                * HEADROOM
                * self.hit_gain
                * (1.0 + t.press * self.vel * self.vel),
        )
    }

    /// The same drum as [`Drum::run`] hears it, through three
    /// microphones: the one close on it, placed at `pan` (-1 left to 1
    /// right, at equal power), and the pair over the kit, which the drum
    /// reaches a little over a thousandth of a second later (the side it
    /// is on sooner than the other), softer, and through different air
    /// to each, so that the two sides are not one sound twice. Returns
    /// (left, right). Call one of the two for a drum, not both in turn.
    pub fn run_stereo(&mut self, pan: f32) -> (f32, f32) {
        self.run_over(pan, OVER_LEVEL)
    }

    /// [`Drum::run_stereo`] with the pair over the kit `over` as loud
    /// against the close one (a snare's close microphone is most of it).
    pub fn run_over(&mut self, pan: f32, over: f32) -> (f32, f32) {
        let over = within(over, 0.0, 1.0);
        let pan = if pan.is_finite() {
            pan.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let close = self.run();
        self.way.push(close);
        let (way, rate) = (&self.way, self.rate);
        let heard = |side: f32| {
            let seconds = OVER.0 + OVER.1 * (1.0 + side * pan);
            way.back(((seconds * rate) as usize).clamp(1, WAY - 1))
        };
        let (left, right) = (heard(1.0), heard(-1.0));
        let [first, second] = &mut self.over;
        let (left, right) = (first.run(left) * over, second.run(right) * over);
        let (l, r) = crate::pan::equal_power(pan);
        (close * l + left, close * r + right)
    }
}

/// Inharmonic ratios for six square oscillators: a metallic cluster.
const METAL: [f32; 6] = [1.0, 1.483, 1.932, 2.546, 2.630, 3.897];

/// Cymbals and hats: six detuned square waves at metallic ratios plus
/// noise, through filters that set the instrument, with a decay to match.
/// Make one with [`Cymbal::hat`], [`Cymbal::crash`] or [`Cymbal::ride`];
/// an open hat is a hat hit with `open` set, and [`Cymbal::choke`] stops it
/// (the closing pedal, or a hand grabbing a crash).
#[derive(Clone)]
pub struct Cymbal {
    rate: f32,
    phases: [f32; 6],
    base: f32,
    env: f32,
    env_fall: f32,
    choke_fall: f32,
    choked: bool,
    filters: [Biquad; 2],
    noise: White,
    noise_mix: f32,
    vel: f32,
    /// Ring time (seconds to fall about 60 dB) when not choked.
    pub ring: f32,
    /// A hat: rings `ring` × 8 when open.
    pub open: bool,
}

impl Cymbal {
    fn make(
        rate: f32,
        seed: u32,
        base: f32,
        filters: [Biquad; 2],
        noise_mix: f32,
        ring: f32,
    ) -> Cymbal {
        let rate = sane(rate);
        Cymbal {
            rate,
            phases: std::array::from_fn(|i| i as f32 * 0.17),
            base,
            env: 0.0,
            env_fall: 1.0,
            choke_fall: fall(rate, 0.01),
            choked: false,
            filters,
            noise: White::new(seed),
            noise_mix,
            vel: 0.0,
            ring,
            open: false,
        }
    }

    /// A hi-hat: bright, tight (0.08 s closed).
    pub fn hat(rate: f32, seed: u32) -> Cymbal {
        Cymbal::make(
            rate,
            seed,
            410.0,
            [
                Biquad::highpass(rate, 7000.0, 0.7),
                Biquad::peak(rate, 10_000.0, 1.0, 4.0),
            ],
            0.5,
            0.08,
        )
    }

    /// A crash: wide, washy, long.
    pub fn crash(rate: f32, seed: u32) -> Cymbal {
        Cymbal::make(
            rate,
            seed,
            330.0,
            [
                Biquad::highpass(rate, 3000.0, 0.6),
                Biquad::peak(rate, 6000.0, 0.7, 3.0),
            ],
            0.7,
            2.2,
        )
    }

    /// A ride: more ping (a pitched bell) and less wash.
    pub fn ride(rate: f32, seed: u32) -> Cymbal {
        Cymbal::make(
            rate,
            seed,
            520.0,
            [
                Biquad::highpass(rate, 2500.0, 0.7),
                Biquad::peak(rate, 4800.0, 3.0, 8.0),
            ],
            0.25,
            1.6,
        )
    }

    pub fn hit(&mut self, vel: f32) {
        self.vel = unit(vel);
        self.env = 1.0;
        self.choked = false;
        let ring = if self.open {
            self.ring * 8.0
        } else {
            self.ring
        };
        self.env_fall = fall(self.rate, within(ring, 0.0, LONGEST) / 6.9);
    }

    pub fn choke(&mut self) {
        self.choked = true;
    }

    pub fn done(&self) -> bool {
        self.env < 1e-4
    }

    pub fn run(&mut self) -> f32 {
        if self.done() {
            return 0.0;
        }
        let mut metal = 0.0;
        for (p, ratio) in self.phases.iter_mut().zip(METAL) {
            let dt = self.base * ratio / self.rate;
            metal += square(*p, dt);
            *p = (*p + dt).fract();
        }
        let x = metal * (1.0 - self.noise_mix) / 6.0 + self.noise.sample() * self.noise_mix;
        let mut y = x;
        for f in &mut self.filters {
            y = f.run(y);
        }
        self.env *= if self.choked {
            self.choke_fall
        } else {
            self.env_fall
        };
        y * self.env * self.vel * 1.5
    }
}

/// How a cymbal sounds: its size, where it shimmers, how much of it is
/// wash, how long it rings. The named ones are a kit's; change the fields
/// (or [`MetalTone::sized`]) for another cymbal of the same kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MetalTone {
    /// Hz the plate's low modes start at: the clang under the wash. A big
    /// ride 300, a crash 400, small hats 500.
    pub low: f32,
    /// Hz the shimmer centres on: 3 to 5 kHz for a crash or a china, 5 to
    /// 6 for a ride, 10 and up for hats.
    pub shimmer: f32,
    /// 0..1: how much of it is wash (the plate in turbulence, its modes
    /// shaken at random for as long as it rings) against its modes as
    /// the stroke left them.
    pub wash: f32,
    /// How much of the low modes' own clang is heard under that (a ride's
    /// body, a china's bark), against the shimmer at 1.
    pub clang: f32,
    /// How hard the plate is driven into itself: 0 a clean plate, a half
    /// a china's trash (1: a china driven to fizz).
    pub trash: f32,
    /// The stick's tick, against the ring at 1 (a ride's ping).
    pub stick: f32,
    /// Seconds the ring takes to build after the stick, as a hard
    /// stroke's energy moves up the plate: none for a hat, tens of ms for
    /// a crash.
    pub bloom: f32,
    /// Seconds its low modes take to fall 60 dB; the top goes in half
    /// that.
    pub ring: f32,
    /// 0..1, a pair of hats: how loose the top one lies on the bottom
    /// one, so how much the two rattle on each other as they ring (0: one
    /// plate, or a pair held shut).
    pub sizzle: f32,
    /// How much metal there is between the clang and the shimmer, against
    /// the shimmer at 1, and the seconds it takes to fall 60 dB at 800 Hz
    /// (longer above, never past `ring`): a stroke's thickness, soon gone
    /// while the top rings on. 0: none.
    pub body: f32,
    pub body_ring: f32,
}

impl MetalTone {
    /// Closed hi-hats, 14 inch: all top and over at once (open:
    /// [`MetalTone::open`]).
    pub const HAT: MetalTone = MetalTone {
        low: 520.0,
        shimmer: 11_000.0,
        wash: 0.55,
        clang: 0.0,
        trash: 0.2,
        stick: 0.5,
        bloom: 0.0,
        ring: 0.14,
        sizzle: 0.2,
        body: 0.0,
        body_ring: 0.5,
    };
    /// A 20 inch ride: the stick's ping on a dry, steady wash.
    pub const RIDE: MetalTone = MetalTone {
        low: 330.0,
        shimmer: 5200.0,
        wash: 0.3,
        clang: 0.12,
        trash: 0.0,
        stick: 1.6,
        bloom: 0.004,
        ring: 3.6,
        sizzle: 0.0,
        body: 0.0,
        body_ring: 0.5,
    };
    /// A 17 inch crash: opens over tens of ms, wide and long.
    pub const CRASH: MetalTone = MetalTone {
        low: 400.0,
        shimmer: 4500.0,
        wash: 0.6,
        clang: 0.05,
        trash: 0.3,
        stick: 0.4,
        bloom: 0.03,
        ring: 3.6,
        sizzle: 0.0,
        body: 0.0,
        body_ring: 0.5,
    };
    /// A 16 inch china: lower, harsh, there at once and soon gone.
    pub const CHINA: MetalTone = MetalTone {
        low: 360.0,
        shimmer: 3400.0,
        wash: 0.45,
        clang: 0.1,
        trash: 0.5,
        stick: 0.6,
        bloom: 0.006,
        ring: 1.5,
        sizzle: 0.0,
        body: 0.0,
        body_ring: 0.5,
    };
    /// The same cymbal `by` times the size (held to 0.25 to 4; a size
    /// that is no number is the cymbal as it is): a bigger plate is lower
    /// and rings longer (a 20 inch crash is `CRASH.sized(1.2)`).
    pub const fn sized(self, by: f32) -> MetalTone {
        let by = if by >= 4.0 {
            4.0
        } else if by >= 0.25 {
            by
        } else if by < 0.25 {
            0.25
        } else {
            1.0
        };
        MetalTone {
            low: self.low / by,
            shimmer: self.shimmer / by,
            bloom: self.bloom * by,
            ring: self.ring * by,
            body_ring: self.body_ring * by,
            ..self
        }
    }

    /// The same cymbal with this much [`MetalTone::body`], this long.
    pub const fn with_body(self, body: f32, body_ring: f32) -> MetalTone {
        MetalTone {
            body,
            body_ring,
            ..self
        }
    }

    /// The same hats, open: they ring eight times as long, lie loose on
    /// each other, and open their mid-bronze body while lowering shimmer
    /// (as CrocellKit and MuldjordKit3 measure: open hats drop ~2 kHz in
    /// centroid as 400-2k Hz opens up). A single plate stays one.
    pub const fn open(self) -> MetalTone {
        MetalTone {
            ring: self.ring * 8.0,
            sizzle: if self.sizzle > 0.0 { 1.0 } else { 0.0 },
            shimmer: if self.body > 0.0 {
                self.shimmer * 0.62
            } else {
                self.shimmer
            },
            body: if self.body > 0.0 {
                self.body * 5.0
            } else {
                0.0
            },
            body_ring: if self.body > 0.0 {
                self.body_ring * 6.5
            } else {
                self.body_ring * 2.5
            },
            ..self
        }
    }

    /// The same cymbal with every knob a number and in reach (a cymbal
    /// that can be built is left as it is).
    fn held(self) -> MetalTone {
        MetalTone {
            low: within(self.low, 0.0, HIGHEST),
            shimmer: within(self.shimmer, 20.0, HIGHEST),
            wash: within(self.wash, 0.0, 1.0),
            clang: within(self.clang, 0.0, 8.0),
            trash: within(self.trash, 0.0, 1.0),
            stick: within(self.stick, 0.0, 8.0),
            bloom: within(self.bloom, 0.0, LONGEST),
            ring: within(self.ring, 0.0, LONGEST),
            sizzle: within(self.sizzle, 0.0, 1.0),
            body: within(self.body, 0.0, 8.0),
            body_ring: within(self.body_ring, 1e-3, LONGEST),
        }
    }
}

/// The low modes of a plate against its lowest: not near whole-number
/// ratios, so nothing in the clang adds up to a pitch.
const LOW_MODES: [f32; 8] = [1.0, 1.31, 1.737, 2.19, 2.683, 3.413, 4.127, 5.02];
/// How many modes the shimmer has, and where they lie against its
/// centre: from `SPAN.0` of it to `SPAN.1` (and no higher than `TOP` Hz,
/// so that small hats have all of theirs where they are heard), thicker
/// at the bottom, each plate's own a little off those (`ODD`, a part of
/// the way to the next: no two of them ever meet).
const HIGH: usize = 28;
/// How many modes the plate's body has, evenly in pitch from under its low
/// modes to under its shimmer.
const BODY: usize = 16;
const SPAN: (f32, f32) = (0.42, 3.0);
const TOP: f32 = 19_000.0;
const ODD: f32 = 0.3;
/// How far a mode's pitch wanders (a part of itself, and as many Hz at
/// least as a mode at `WANDER_FROM` Hz does): the plate is in chaos, no
/// mode holds still, and each line of the spectrum is a band.
const WANDER: f32 = 0.02;
const WANDER_FROM: f32 = 8000.0;
/// What a full stroke's ring is turned to, the stroke's energy that has
/// moved up the plate against what the stick left there, the plate's own
/// low swing in that against its turbulence, and the turbulence that
/// goes on against the ring.
const PLATE_LEVEL: f32 = 0.3;
const BLOOM: f32 = 0.65;
const CUBIC: f32 = 1.0;
const WASH: f32 = 0.65;
/// The stick's own tick and a pair's rattle, against the ring.
const TICK: f32 = 0.6;
const BUZZ: f32 = 0.8;
/// Seconds a choked plate takes to fall 60 dB.
const GRABBED: f32 = 0.06;

/// How strongly the plate answers `ratio` times its shimmer's centre: a
/// rounded hill, half as high an octave either side for `steep` 1.
fn hill(ratio: f32, steep: f32) -> f32 {
    let octaves = ratio.max(1e-3).log2();
    1.0 / (1.0 + steep * octaves * octaves)
}
/// How steep that hill is for what the stick leaves, and for what moves
/// up the plate after it (which spreads wider).
const STEEP: (f32, f32) = (1.6, 0.7);

/// Seconds the shimmer's mode at `ratio` times its centre takes to fall
/// 60 dB on a plate that rings `ring`: the top goes first.
fn lasts(ring: f32, ratio: f32) -> f32 {
    ring / (0.7 + 0.4 * ratio)
}

/// A cymbal or a pair of hats: a round plate's modes, eight low ones
/// (the clang) and twenty-eight through its shimmer, each wandering in
/// pitch. The stick rings them as far up as it is hard, and a soft
/// stroke is a soft stick: its ring is duller, not only quieter. A
/// hard stroke bends the plate so far that it stiffens (von Kármán's
/// plate: the force that brings it back goes with the cube of how far it
/// is bent), and over the tens of ms the stroke's wave takes to spread
/// that carries its energy from the low modes into the high ones: the
/// ring builds and brightens after the stick, by the square of the
/// stroke, so hardly at all for a soft one (Chaigne, Touzé and Thomas,
/// "Nonlinear vibrations and chaos in gongs and cymbals", Acoustical
/// Science and Technology 26, 2005). As long as it rings the plate is in
/// turbulence, shaking its own modes at random (its wash). Its top dies
/// first and its low modes last. A pair of hats lying loose on each
/// other rattle as the low modes open and shut the gap between them.
/// [`Metal::choke`] stops it (the closing pedal, or a hand grabbing a
/// crash). A mode that the sample rate cannot carry is left out, so a
/// small plate pitched far up thins and never folds back.
#[derive(Clone, Copy, Debug)]
pub struct Metal {
    rate: f32,
    tone: MetalTone,
    low: Modal<8>,
    high: Modal<HIGH>,
    /// The body's modes, and where each lies between its ends (0..1).
    mid: Modal<BODY>,
    places: [f32; BODY],
    leans: [f32; BODY],
    /// Where each high mode lies against the shimmer's centre, and how
    /// far it has wandered.
    ratios: [f32; HIGH],
    wander: [f32; HIGH],
    /// Samples between steps of the wander, and until the next.
    every: u32,
    until: u32,
    /// How long it has to ring (1 at the stroke, 60 dB down after the
    /// tone's `ring`), the stroke's wave still spreading, the stick's
    /// tick, and how far the low modes last swung.
    env: f32,
    env_fall: f32,
    wave: f32,
    wave_fall: f32,
    tick: f32,
    tick_fall: f32,
    swung: f32,
    swung_fall: f32,
    choke_fall: f32,
    choked: bool,
    edge: Biquad,
    noise: White,
    vary: White,
    steady: bool,
    vel: f32,
    vel_loud: f32,
    hit_gain: f32,
    spread: f32,
    lasting: f32,
    drive: f32,
    drive_inv: f32,
    /// Active sizzle & clang & stick for this stroke (reflects `place`/`pedal`).
    active_sizzle: f32,
    active_clang: f32,
    active_stick: f32,
    /// Expressive controls (defaults preserve the plate's own sound):
    /// strike place `0..1` (0 bell, 0.5 bow, 1 edge), damping `0..1`,
    /// stick tip brightness `-1..1`, ring multiplier `0.25..2.5`, and
    /// hi-hat pedal openness (`< 0` = plate's own tone, `0..1` = closed..open).
    pub place: f32,
    pub damp: f32,
    pub bright: f32,
    pub ring_scale: f32,
    pub pedal: f32,
    pub wear: f32,
    pub attack: f32,
}

impl Metal {
    /// A cymbal at `rate` samples a second (a rate that is no number, or
    /// under one, is one sample a second, as a [`Drum`]'s is).
    pub fn new(rate: f32, seed: u32, tone: MetalTone) -> Metal {
        Metal::plate(rate, seed, seed, tone)
    }

    /// The cymbal `plate` is, struck with the turbulence of `seed`: where
    /// its modes lie is the plate's own, so the same `plate` struck again
    /// on another seed is the same bronze rung another way (a ride ridden
    /// is one ride, not a new one each stroke).
    pub fn plate(rate: f32, plate: u32, seed: u32, tone: MetalTone) -> Metal {
        let (rate, tone) = (sane(rate), tone.held());
        let top = rate * 0.45;
        let shimmer = tone.shimmer.clamp(20.0, top.max(20.0));
        let mut cast = White::new(plate);
        let span = (TOP / tone.shimmer.max(1.0)).clamp(2.0 * SPAN.0, SPAN.1);
        let ratios = std::array::from_fn(|k| {
            let along = (k as f32 + ODD * cast.sample()).max(0.0) / (HIGH - 1) as f32;
            SPAN.0 + (span - SPAN.0) * along * along.sqrt()
        });
        // (Its own draws: the plate without a body is as it was.)
        let mut dents = White::new(plate ^ 0x5EED_B0D7);
        let places = std::array::from_fn(|k| {
            ((k as f32 + 0.5 + ODD * dents.sample()) / BODY as f32).clamp(0.0, 1.0)
        });
        let noise = if plate == seed {
            cast
        } else {
            White::new(seed)
        };
        let ring = tone.ring.max(1e-3);
        let spread = (6.0 / (tone.bloom.max(1e-4) * rate)).sqrt();
        let lasting = (83.0 / (ring * rate)).sqrt();
        let drive = 1.0 + 5.0 * tone.trash.clamp(0.0, 1.0);
        let drive_inv = 1.0 / drive.powf(0.75);
        Metal {
            rate,
            tone,
            low: Modal::new(rate, [(0.0, 0.1, 0.0); 8]),
            high: Modal::new(rate, [(0.0, 0.1, 0.0); HIGH]),
            mid: Modal::new(rate, [(0.0, 0.1, 0.0); BODY]),
            places,
            leans: [0.0; BODY],
            ratios,
            wander: [0.0; HIGH],
            every: (rate / 1400.0).max(1.0) as u32,
            until: 0,
            env: 0.0,
            env_fall: 1.0,
            wave: 0.0,
            wave_fall: 1.0,
            tick: 0.0,
            tick_fall: fall(rate, 0.0025),
            swung: 0.0,
            swung_fall: fall(rate, 0.01),
            choke_fall: fall(rate, 0.01),
            choked: false,
            edge: Biquad::highpass(rate, (shimmer * 0.45).min(top), 0.6),
            noise,
            vary: White::new(seed.wrapping_mul(0x9E37_79B9).wrapping_add(0x5EED_C7AB)),
            steady: false,
            vel: 0.0,
            vel_loud: 0.0,
            hit_gain: 1.0,
            spread,
            lasting,
            drive,
            drive_inv,
            active_sizzle: tone.sizzle,
            active_clang: tone.clang,
            active_stick: tone.stick,
            place: 0.5,
            damp: 0.0,
            bright: 0.0,
            ring_scale: 1.0,
            pedal: -1.0,
            wear: 0.0,
            attack: 0.0,
        }
    }

    /// Leaves every stroke unvaried (for machine cymbals/hats such as 909 or dull-hat).
    pub fn steady(mut self) -> Metal {
        self.steady = true;
        self
    }

    /// Moves a hi-hat's pedal while it rings (`0` tight closed .. `1` wide open;
    /// `< 0` returns to the plate's own setting). Closing a ringing hat smoothly
    /// damps its plates without clicks (Sekiguchi & Samejima 2023).
    pub fn set_pedal(&mut self, pedal: f32) {
        let prev = self.pedal;
        self.pedal = if pedal.is_finite() {
            pedal.clamp(-1.0, 1.0)
        } else {
            -1.0
        };
        if self.tone.sizzle > 0.0 && self.pedal >= 0.0 && !self.done() {
            let closed = 1.0 - self.pedal;
            // Closing the pedal below its prior openness damps ringing plates smoothly.
            if prev < 0.0 || self.pedal < prev - 0.02 {
                let damp_s = (0.04 + 0.55 * self.pedal * self.pedal).max(GRABBED * 0.7);
                if closed > 0.25 {
                    self.low.damp(damp_s);
                    self.high.damp(damp_s);
                    self.mid.damp(damp_s);
                    self.env_fall = self.env_fall.min(fall(self.rate, damp_s / 6.9));
                }
            }
        }
    }

    pub fn hit(&mut self, vel: f32) {
        self.hit_tuned(vel, 1.0);
    }

    /// Struck at `vel`, this stroke's low modes and shimmer `ratio` times
    /// its tone's (a cymbal tuned: a plate a little smaller or larger; held
    /// to an eighth to eight times, and to what the rate carries).
    pub fn hit_tuned(&mut self, vel: f32, ratio: f32) {
        let vel = unit(vel);
        let [pitch_v, ring_v, level_v] = if self.steady {
            [0.0; 3]
        } else {
            [(); 3].map(|()| self.vary.sample())
        };
        let ratio = if ratio.is_finite() {
            (ratio * (1.0 + 0.003 * pitch_v)).clamp(0.125, 8.0)
        } else {
            1.0
        };
        let place = within(self.place, 0.0, 1.0);
        let damp_ctl = within(self.damp, 0.0, 1.0);
        let bright_ctl = within(self.bright, -1.0, 1.0);
        let ring_ctl = within(self.ring_scale, 0.25, 2.5);
        let age_ctl = within(self.wear, -1.0, 1.0);
        let attack_ctl = within(self.attack, -1.0, 1.0);
        // Bell (0) vs bow (0.5) vs edge (1.0): bell boosts clang & stick ping,
        // edge boosts wash, body, and chaotic bloom (Samejima 2021).
        let edge_bias = (place - 0.5) * 2.0; // -1 bell .. +1 edge
        let mut t = MetalTone {
            low: self.tone.low * ratio,
            shimmer: carried(
                self.rate,
                self.tone.shimmer * ratio * (1.0 - 0.14 * edge_bias) * 2.0f32.powf(-0.45 * age_ctl),
            ),
            wash: if self.tone.wash > 0.0 || edge_bias > 0.0 || age_ctl > 0.0 {
                (self.tone.wash + 0.25 * edge_bias + 0.25 * age_ctl).clamp(0.0, 0.98)
            } else {
                0.0
            },
            clang: (self.tone.clang * (1.0 - 0.5 * edge_bias) + (0.28 * (-edge_bias).max(0.0)))
                .clamp(0.0, 8.0),
            stick: (self.tone.stick
                * (1.0 - 0.45 * edge_bias)
                * (1.0 + 0.35 * bright_ctl).max(0.25)
                * 2.0f32.powf(0.85 * attack_ctl - 0.25 * age_ctl))
            .clamp(0.0, 8.0),
            bloom: (self.tone.bloom
                * (1.0 + 0.65 * edge_bias)
                * 2.0f32.powf(-0.55 * attack_ctl + 0.25 * age_ctl))
            .max(0.0),
            body: (self.tone.body * (1.0 + 0.45 * edge_bias)).max(0.0),
            ..self.tone
        };
        let drive = 1.0 + 5.0 * (self.tone.trash + 0.35 * age_ctl).clamp(0.0, 1.0);
        self.drive = drive;
        self.drive_inv = 1.0 / drive.powf(0.75);
        // Continuous hi-hat pedal distance (Sekiguchi & Samejima 2023):
        // closed (0) -> semi-open peak collision rattle (0.45) -> wide open wash (1.0).
        if self.tone.sizzle > 0.0 && self.pedal >= 0.0 {
            let p = self.pedal.clamp(0.0, 1.0);
            let base_closed_ring = if self.tone.sizzle >= 0.9 {
                self.tone.ring / 8.0
            } else {
                self.tone.ring
            };
            t.ring = base_closed_ring * (1.0 + 7.0 * p * p.sqrt());
            // Collision sizzle peaks around semi-open (p ~ 0.48), stays active open, tight shut at 0.
            let semi = 1.0 - ((p - 0.48) / 0.52).powi(2);
            t.sizzle = (0.08 + 0.92 * semi.max(0.45 * p)).clamp(0.0, 1.0);
            t.shimmer = carried(self.rate, t.shimmer * (1.0 - 0.20 * p));
            if t.body > 0.0 {
                let base_body = if self.tone.sizzle >= 0.9 {
                    self.tone.body / 2.2
                } else {
                    self.tone.body
                };
                t.body = base_body * (1.0 + 1.4 * p);
                t.body_ring = self.tone.body_ring * (0.45 + 0.85 * p);
            }
        }
        let ring =
            (t.ring.max(1e-3) * (1.0 + 0.025 * ring_v) * ring_ctl * 2.0f32.powf(-0.30 * age_ctl)
                / (1.0 + 4.5 * damp_ctl))
                .max(0.015);
        self.active_sizzle = t.sizzle.clamp(0.0, 1.0);
        self.active_clang = t.clang;
        self.active_stick = t.stick;
        self.vel = vel;
        self.vel_loud = vel * vel.sqrt();
        self.hit_gain = if vel > 0.0 { 1.0 + 0.11 * level_v } else { 0.0 };
        self.env = 1.0;
        self.choked = false;
        self.env_fall = fall(self.rate, ring / 6.9);
        // The low modes, struck: the lowest rings longest.
        let mut all = 0.0;
        for (k, ratio) in LOW_MODES.into_iter().enumerate() {
            let above = k as f32;
            let amp = 1.0 / (1.0 + 0.3 * above);
            all += amp;
            self.low
                .set(k, t.low * ratio, 1.15 * ring / (1.0 + 0.06 * above), amp);
        }
        self.low.strike(vel / all);
        if t.body > 0.0 {
            let (from, to) = (0.7 * t.low, (SPAN.0 * t.shimmer).max(t.low));
            let each = PLATE_LEVEL * t.body * (2.0 / BODY as f32).sqrt();
            let b_ring = (t.body_ring * ring_ctl / (1.0 + 3.5 * damp_ctl)).max(0.01);
            for (k, place) in self.places.into_iter().enumerate() {
                let hz = from * (to / from.max(1.0)).powf(place);
                let lasts = (b_ring * (hz / 800.0).powf(0.8)).min(1.15 * ring.max(b_ring));
                let amp = if hz < 0.45 * self.rate { each } else { 0.0 };
                // (Every other one turned over: no one push of them all.)
                let way = if k % 2 == 0 { 1.0 } else { -1.0 };
                self.mid.set(k, hz, lasts, way * amp);
            }
            self.mid.strike(vel);
        }
        // The shimmer's modes, struck as far up as the stick is hard:
        // above `hard` Hz it leaves less and less. Then set to be rung
        // by what moves up the plate, which favours the top.
        let hard = t.shimmer * (1.0 + 1.2 * vel) * 2.0f32.powf(0.65 * bright_ctl);
        let carried = |hz: f32| hz < 0.45 * self.rate;
        let hills = |steep: f32| {
            self.ratios.map(|r| {
                if carried(t.shimmer * r) {
                    hill(r, steep)
                } else {
                    0.0
                }
            })
        };
        let (hills, mut risen) = (hills(STEEP.0), hills(STEEP.1));
        for (amp, ratio) in risen.iter_mut().zip(self.ratios) {
            *amp *= ratio * ratio.sqrt();
        }
        // (Either set of them, all at once, is as loud as the other.)
        let unit = |amps: &[f32; HIGH]| {
            let power: f32 = amps.iter().map(|a| 0.5 * a * a).sum();
            PLATE_LEVEL / power.max(1e-9).sqrt()
        };
        let wash = t.wash.clamp(0.0, 1.0);
        let pitches = self
            .ratios
            .map(|ratio| (t.shimmer * ratio, lasts(ring, ratio)));
        let struck = unit(&hills) * (2.0 * (1.0 - wash)).sqrt();
        for (k, ((hz, lasts), hill)) in pitches.into_iter().zip(hills).enumerate() {
            let left = 1.0 / (1.0 + (hz / hard) * (hz / hard));
            let mode_v = if self.steady {
                1.0
            } else {
                1.0 + 0.22 * self.vary.sample()
            };
            self.high.set(k, hz, lasts, hill * left * struck * mode_v);
        }
        self.high.strike(vel);
        let moved = unit(&risen) * (2.0 * wash).sqrt();
        for (k, ((hz, lasts), rise)) in pitches.into_iter().zip(risen).enumerate() {
            self.high.set(k, hz, lasts, rise * moved);
        }
        // The stroke's wave: gone (as energy) in `bloom`.
        let bloom = t.bloom.max(0.0);
        self.wave = if bloom > 0.0 { vel } else { 0.0 };
        self.wave_fall = fall(self.rate, 2.0 * bloom);
        self.tick = vel * (0.4 + 0.6 * vel);
    }

    pub fn choke(&mut self) {
        if !self.choked {
            self.low.damp(GRABBED);
            self.high.damp(GRABBED);
            self.mid.damp(GRABBED);
        }
        self.choked = true;
    }

    pub fn done(&self) -> bool {
        self.env < 1e-4
    }

    pub fn run(&mut self) -> f32 {
        if self.done() {
            return 0.0;
        }
        let t = self.tone;
        if self.until == 0 {
            self.until = self.every;
            for (k, (w, ratio)) in self.wander.iter_mut().zip(self.ratios).enumerate() {
                *w = 0.9 * *w + 0.44 * WANDER * self.noise.sample();
                let wide = (WANDER_FROM / (t.shimmer * ratio).max(1.0)).max(1.0);
                self.high.lean(k, *w * wide);
            }
            if t.body > 0.0 {
                for (k, w) in self.leans.iter_mut().enumerate() {
                    *w = 0.9 * *w + 0.44 * WANDER * self.noise.sample();
                    self.mid.lean(k, *w);
                }
            }
        }
        self.until -= 1;
        let white = self.noise.sample();
        let low = self.low.run(0.0);
        // What rings the high modes after the stick, the more of it the
        // more of the plate is wash: the stroke's wave (by its square:
        // the plate's stiffening), half the plate's own low swing and
        // half turbulence, and the turbulence that goes on
        // for as long as the plate rings hard (by the square of how
        // hard: a soft ring is clean). (Noise rings a mode by the
        // root of how long it is at it: each is scaled to its time.)
        let level = self.env * self.vel;
        let moved = self.wave * self.wave * BLOOM * self.spread * (white + CUBIC * low)
            + level * level * WASH * self.lasting * white;
        let high = self.high.run(if self.choked { 0.0 } else { moved });
        self.wave = fallen(self.wave, self.wave_fall);
        // A pair of hats: the gap between them opens and shuts as the
        // low modes swing, and they rattle as it shuts.
        let edge = self.edge.run(white);
        self.swung = (self.swung * self.swung_fall).max(low.abs());
        let sizzle = self.active_sizzle;
        let (held, buzz) = if sizzle > 0.0 {
            let shut = 0.5 + 0.5 * (low / self.swung.max(1e-9)).clamp(-1.0, 1.0);
            let loud = self.env * self.vel_loud;
            let buzz_scale = if t.body > 0.0 { 0.45 * BUZZ } else { BUZZ };
            (
                1.0 - 0.5 * sizzle * shut,
                edge * shut * shut * sizzle * loud * buzz_scale,
            )
        } else {
            (1.0, 0.0)
        };
        // A plate driven into itself: its swings bent flat, more bands
        // yet (and a soft ring left as it is).
        let body = if t.body > 0.0 { self.mid.run(0.0) } else { 0.0 };
        let plate =
            soft((high * held + low * self.active_clang + body) * self.drive) * self.drive_inv;
        let stick = edge * self.tick * self.active_stick * TICK;
        self.env *= if self.choked {
            self.choke_fall
        } else {
            self.env_fall
        };
        self.tick = fallen(self.tick, self.tick_fall);
        // (Its last 20 dB before it is done, it is faded out.)
        (plate + stick + buzz) * (self.env * 1e3).min(1.0) * self.hit_gain
    }
}
crate::restore_copy!(Metal);
crate::restore_fields!(Drum {
    rate,
    tone,
    head,
    under,
    full,
    age,
    contact,
    until,
    tick,
    tick_fall,
    wires,
    wires_fall,
    wire_lift,
    wire_rise,
    dropped,
    drop_fall,
    beat,
    beat_fall,
    beat_tone,
    puff,
    puff_fall,
    puff_tone,
    knock,
    wire_tone,
    noise,
    vary,
    vel,
    hit_gain,
    rim_boost,
    swung,
    energy,
    energy_fall,
    bent,
    idle,
    place,
    damp,
    bright,
    wires_scale,
    ring_scale,
    wear,
    attack,
    way,
    over
});
crate::restore_copy!(DrumTone);
