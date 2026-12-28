//! A bass synthesiser whose sound moves: one model, a few numbers
//! ([`Patch`]), and one thing that is played, its mouth.
//!
//! The voice is two of one chain, a stereo channel each, their oscillators
//! detuned apart ([`Patch::unison`]): what speaks is wide because the two
//! sides are two players, not a copy of one. A chain:
//! - **what speaks**: three sawtooths (one in tune, one so many cents over it
//!   and one as far under) crossfaded with a sine whose phase a second sine
//!   pushes about, that second sine fed back on itself ([`Patch::feedback`]:
//!   the further, the rougher), all an octave or so over the note; and a
//!   touch of high-passed noise ([`Patch::noise`]), the breath in it;
//! - **the mouth's filter**: a resonant low-pass of four poles, which the
//!   mouth opens;
//! - **the drive**: a soft clip crossfaded with a wavefolder, run at four
//!   times the sample rate;
//! - **the throat, after the drive**: two band-passes side by side (the two
//!   lowest resonances of a throat, which make a buzz a vowel) added over the
//!   whole driven sound, never in its place, so the body under them stays and
//!   the vowel is not smeared by the distortion: it talks ([`Patch::talk`]:
//!   the more the mouth opens, the louder the vowel);
//! - **the filter after it**: a resonant low-pass of four poles that the
//!   mouth opens too ([`Patch::after`], [`Patch::after_q`]): a growl is a
//!   filter closing on its distortion, so a shut mouth is dark however hard
//!   it is driven; then a soft ceiling, so its resonance rings without ever
//!   reaching full scale.
//!
//! The sides (what the two channels do not share) are high-passed at eight
//! poles over [`WIDE_FROM`], so the bottom is the same in both. Under it all,
//! added after everything that distorts, a sine on the note itself with a
//! little of its second harmonic ([`Patch::warmth`], so it is heard where a
//! speaker plays no sub): the sub, the same in both channels. A last soft
//! ceiling keeps every sample under full scale at any level a note asks.
//!
//! The mouth is one number, 0 shut to 1 open: where both low-passes cut,
//! how far the phase is pushed and where the two band-passes sit, each
//! between the patch's shut and open values (the frequencies by ratio, so
//! that half open is the geometric middle). It is resolved in one place,
//! every sample the voice sounds, held or let go: the note's own gesture
//! ([`Mouth`], smoothed: the speed of a wobble is the length of the notes it
//! is written in, and how far the mouth opens is how hard the note is played)
//! plus what plays it from outside ([`Wobble::express`]: sample-true), held
//! between shut and open. Where what drives it changes (a note takes over,
//! a note is let go), the change is crossfaded, falling away with a time
//! constant of [`HANDOFF`] seconds (most of the way in three of them): the
//! mouth never jumps.
//!
//! One note at a time. A note played while another sounds takes the
//! voice over: the oscillators run on, the pitch slides there in a few
//! milliseconds and the mouth goes on from where it was, so a line of
//! notes end to end is one sound that moves, with no click between
//! them.
//!
//! Not in the model: an envelope on the pitch (a dive: a note's pitch is
//! played from outside), more than one note, anything that moves by itself
//! (it has no oscillator under the hearing range: every movement is a
//! note's or a port's).

use crate::combine::Oversampled;
use crate::filter::{OnePole, Svf};
use crate::noise::White;
use crate::osc::{Phase, sin_turns};
use crate::part::{Param, Part, Rate, Table};
use crate::shape::{fold, soft};
use crate::smooth::{Smoother, lerp};
use std::f32::consts::{PI, TAU};

/// The model's numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch {
    /// How many octaves over the note what speaks is (the sub is on the
    /// note).
    pub octave: f32,
    /// How far the outer two sawtooths are from the middle one, cents.
    pub detune: f32,
    /// How far apart the two channels' players are tuned, cents (each half
    /// of it off the note, one sharp, one flat).
    pub unison: f32,
    /// What speaks: 0 the sawtooths, 1 the modulated sine.
    pub blend: f32,
    /// The modulating sine's frequency over the modulated one's, and how
    /// much of its own last sample pushes its phase (radians: 0 a sine,
    /// about 1.5 nearly a sawtooth).
    pub ratio: f32,
    pub feedback: f32,
    /// How far the phase is pushed, radians: mouth shut, mouth open.
    pub index: (f32, f32),
    /// The high-passed noise added to what speaks, against it.
    pub noise: f32,
    /// Where the mouth's low-pass cuts, Hz: mouth shut, mouth open.
    pub cutoff: (f32, f32),
    /// The mouth's low-pass's resonance (its Q).
    pub resonance: f32,
    /// How loud the throat's vowel is over the driven sound with the mouth
    /// shut (0 none, 1 its peaks twice the sound's level there).
    pub throat: f32,
    /// The two band-passes' centres, Hz: mouth shut, mouth open.
    pub formants: ((f32, f32), (f32, f32)),
    /// How far the open mouth brings the vowel up toward its loudest (0 not
    /// at all, 1 all the way): it talks the more it opens.
    pub talk: f32,
    /// The gain into the drive.
    pub drive: f32,
    /// The body: the sound under the drive's reach (the mouth's filter's
    /// output, low-passed at [`BODY`]) added clean after it, against the
    /// driven sound: the chest the fold would grind away.
    pub body: f32,
    /// The drive: 0 a soft clip, 1 a wavefolder.
    pub fold: f32,
    /// Where the low-pass after the drive cuts, Hz: mouth shut, mouth
    /// open; and its resonance (its Q).
    pub after: (f32, f32),
    pub after_q: f32,
    /// How much louder an open mouth is than a shut one (the voice times 1
    /// plus this, times the mouth): a resonant filter rings hardest on the
    /// dense low harmonics of a mouth half open and passes a sparse top wide
    /// open, so without it the wub would be loudest short of its widest.
    pub open: f32,
    /// The sub's level against what speaks, and how much of its second
    /// harmonic it has (against its first).
    pub sub: f32,
    pub warmth: f32,
    /// Where what speaks is cut off under, Hz, so that it leaves the bottom
    /// to the sub.
    pub floor: f32,
    /// How loud all of it goes into the last ceiling, and how much louder it
    /// is after it (factors): under the ceiling a patch keeps its own sound,
    /// and after it two patches are made as loud as each other.
    pub level: f32,
    pub makeup: f32,
}

impl Patch {
    /// The lowest and the highest note the model plays (MIDI): from C1,
    /// whose sub at 33 Hz is about the lowest a sine is heard as a
    /// note, to C4: three octaves, as a bass has. A note outside it is
    /// played at its nearest end.
    pub const RANGE: (f32, f32) = (24.0, 60.0);

    /// Sawtooths through a resonant low-pass, clipped softly: the mouth
    /// is the filter.
    pub const WOBBLE: Patch = Patch {
        octave: 1.0,
        detune: 14.0,
        unison: 16.0,
        blend: 0.0,
        ratio: 1.0,
        feedback: 0.0,
        index: (0.0, 0.0),
        noise: 0.02,
        cutoff: (120.0, 3600.0),
        resonance: 2.2,
        throat: 0.0,
        formants: ((300.0, 700.0), (750.0, 1250.0)),
        talk: 0.3,
        drive: 2.5,
        body: 0.3,
        fold: 0.0,
        after: (130.0, 9_000.0),
        after_q: 1.4,
        open: 1.0,
        sub: 0.7,
        warmth: 0.12,
        floor: 110.0,
        level: 1.0,
        makeup: 1.0,
    };

    /// A modulated sine fed back on itself beside detuned sawtooths, a
    /// throat that talks after a fold: the mouth is how far the phase is
    /// pushed, which vowel the throat says and where both filters cut.
    pub const GROWL: Patch = Patch {
        octave: 1.0,
        detune: 11.0,
        unison: 20.0,
        blend: 0.65,
        ratio: 1.0,
        feedback: 0.9,
        index: (0.4, 4.0),
        noise: 0.03,
        cutoff: (180.0, 6500.0),
        resonance: 0.8,
        throat: 0.35,
        formants: ((380.0, 760.0), (820.0, 1750.0)),
        talk: 0.6,
        drive: 3.5,
        body: 0.5,
        fold: 0.45,
        after: (130.0, 12_000.0),
        after_q: 1.8,
        open: 2.0,
        sub: 0.72,
        warmth: 0.15,
        floor: 110.0,
        level: 1.0,
        makeup: 1.0,
    };
}

/// How the mouth moves over a note's length. Each moves smoothly, so
/// none clicks; those that move more than once in a note are for notes
/// of a beat or longer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mouth {
    /// It opens and shuts again, once: shut at both ends, open in the
    /// middle.
    Wub,
    /// From shut to open.
    Opening,
    /// From open to shut.
    Closing,
    /// Held open.
    Open,
    /// Held shut.
    Shut,
    /// It opens slowly, gathering, until nearly three quarters of the
    /// way, and snaps shut: shut at both ends, a long wub that breathes.
    Swell,
    /// It opens and shuts twice, evenly. (This and the two after it
    /// are a [`Mouth::Wub`] on a note shorter than [`QUICKEST`].)
    TwoWubs,
    /// It opens and shuts five times, each quicker than the last: the
    /// last goes four times as fast as the first.
    SlowToFast,
    /// As [`Mouth::SlowToFast`] the other way round: slowing down.
    FastToSlow,
}

/// Where the mouth is at its widest in a [`Mouth::Swell`].
const SWELL_TOP: f32 = 0.72;

/// From 0 at `u` 0 to 1 at `u` 1, flat at both ends (a raised cosine).
fn lift(u: f32) -> f32 {
    0.5 - 0.5 * (PI * u).cos()
}

/// Open and shut once a turn, `turns` turns in: shut at every whole one.
fn cycle(turns: f32) -> f32 {
    0.5 - 0.5 * (TAU * turns).cos()
}

/// The turns a [`Mouth::SlowToFast`] has made `along` its note: going at
/// two turns a note at its start and eight at its end, steadily faster,
/// five in all.
fn faster(along: f32) -> f32 {
    along * (2.0 + 3.0 * along)
}

impl Mouth {
    /// Where the mouth is `along` a note (0 its start, 1 its end), 0
    /// shut to 1 open.
    pub fn at(self, along: f32) -> f32 {
        let x = along.clamp(0.0, 1.0);
        match self {
            Mouth::Wub => (PI * x).sin(),
            Mouth::Opening => x,
            Mouth::Closing => 1.0 - x,
            Mouth::Open => 1.0,
            Mouth::Shut => 0.0,
            Mouth::Swell if x < SWELL_TOP => lift(x / SWELL_TOP).powf(1.6),
            Mouth::Swell => lift((1.0 - x) / (1.0 - SWELL_TOP)),
            Mouth::TwoWubs => cycle(2.0 * x),
            Mouth::SlowToFast => cycle(faster(x)),
            Mouth::FastToSlow => cycle(faster(1.0 - x)),
        }
        .clamp(0.0, 1.0)
    }
}

/// Seconds the pitch takes to slide to a new note, the gesture to follow
/// where it is told, the voice to speak and to fall silent (each a time
/// constant), and the time constant a change of what drives the mouth is
/// crossfaded with.
const GLIDE: f32 = 0.006;
const FOLLOW: f32 = 0.003;
const SPEAK: f32 = 0.003;
const LET_GO: f32 = 0.01;
pub const HANDOFF: f32 = 0.004;
/// The band-passes' Q: wide enough to bridge the harmonics of a low note
/// (a narrower one falls between them and flutters as it moves).
const FORMANT_Q: f32 = 3.5;
/// How loud the vowel's peaks are over the driven sound at their loudest
/// (the throat at 1): twice it.
const VOWEL: f32 = 1.0;
/// The first of a low-pass's two filters: no resonance of its own.
const FLAT_Q: f32 = 0.707;
/// Over this the voice is wide (Hz).
pub const WIDE_FROM: f32 = 180.0;
/// How loud what speaks is against the sub, and the soft ceiling's knee:
/// under it a sample passes as it is, over it it bends toward full scale
/// and never reaches it.
const VOICE: f32 = 0.55;
const KNEE: f32 = 0.8;
/// The noise's corner (Hz): only its top is breath.
const HISS: f32 = 2_000.0;
/// Where the body is low-passed (Hz): the chest of a bass, under its
/// vowels.
pub const BODY: f32 = 600.0;

/// The wobble's drive at four times the rate: a soft clip crossfaded with a
/// wavefolder by `FOLD`.
#[derive(Clone, Copy, Debug, Default)]
struct Shaper {
    fold: f32,
}

impl Part for Shaper {
    type Frame = f32;
    const PARAMS: Table = Table::new(&[Param {
        name: "FOLD",
        unit: "Ratio",
        lo: 0.0,
        hi: 1.0,
        default: 0.0,
        rate: Rate::Block,
    }]);

    fn set(&mut self, p: &[f32]) {
        if let [fold, ..] = *p {
            self.fold = fold;
        }
    }

    fn run(&mut self, x: f32) -> f32 {
        lerp(soft(x), fold(x), self.fold)
    }

    fn reset(&mut self) {}

    fn quiet(&self) -> bool {
        true
    }
}
/// A mouth that moves more than once a note moves once, as a wub, on a
/// note shorter than this (seconds): so that none moves faster than
/// about a dozen times a second, which is heard as a buzz, not a wobble.
const QUICKEST: f32 = 0.6;
/// Under this level a voice let go is silent.
const SILENT: f32 = 1e-5;

/// A soft ceiling: `x` as it is under [`KNEE`], bent smoothly toward full
/// scale over it (the slope 1 at the knee, falling to 0), never reaching
/// it.
fn ceiling(x: f32) -> f32 {
    let a = x.abs();
    if a <= KNEE {
        return x;
    }
    let room = 1.0 - KNEE;
    let over = ((a - KNEE) / room).min(9.0);
    let bent = KNEE + room * (over / (1.0 + over * over).sqrt()) * 0.999;
    bent.copysign(x)
}

/// Where the three saws start, turns: apart, so that they do not pile up at the
/// start of every note.
const APART: [f32; 3] = [0.0, 0.37, 0.71];
/// Each channel's noise.
const SEEDS: [u32; 2] = [0x5EED_0001, 0x5EED_0002];

/// What both channels share for one sample: where every filter sits for
/// the mouth, how far the phase is pushed, and how loud the vowel is.
#[derive(Clone, Copy)]
struct Tuning {
    cutoff: f32,
    centres: [f32; 2],
    after: f32,
    index: f32,
    vowel: f32,
}

/// One channel's player: what speaks, the mouth's filter, the drive, the
/// throat and the filter after it.
#[derive(Clone)]
struct Chain {
    saws: [Phase; 3],
    carrier: Phase,
    modulator: Phase,
    /// The modulator's last sample, fed back.
    fed: f32,
    noise: White,
    hiss: OnePole,
    low: [Svf; 2],
    over: Oversampled<4, Shaper>,
    chest: [OnePole; 2],
    formants: [Svf; 2],
    after: [Svf; 2],
    floor: OnePole,
}

impl Chain {
    fn new(rate: f32, p: &Patch, seed: u32) -> Chain {
        Chain {
            saws: APART.map(Phase::from),
            carrier: Phase::default(),
            modulator: Phase::default(),
            fed: 0.0,
            noise: White::new(seed),
            hiss: OnePole::new(rate, HISS),
            low: [
                Svf::new(rate, p.cutoff.0, FLAT_Q),
                Svf::new(rate, p.cutoff.0, p.resonance),
            ],
            over: Oversampled::new(Shaper {
                fold: p.fold.clamp(0.0, 1.0),
            }),
            chest: [OnePole::new(rate, BODY); 2],
            formants: [
                Svf::new(rate, p.formants.0.0, FORMANT_Q),
                Svf::new(rate, p.formants.0.1, FORMANT_Q),
            ],
            after: [
                Svf::new(rate, p.after.0, p.after_q),
                Svf::new(rate, p.after.0, p.after_q),
            ],
            floor: OnePole::new(rate, p.floor),
        }
    }

    /// As made, in place (allocating nothing): every filter at rest, the
    /// oscillators from the start, the noise from `seed`.
    fn reset(&mut self, rate: f32, p: &Patch, seed: u32) {
        self.saws = APART.map(Phase::from);
        (self.carrier, self.modulator, self.fed) = (Phase::default(), Phase::default(), 0.0);
        self.noise = White::new(seed);
        self.hiss = OnePole::new(rate, HISS);
        self.low = [
            Svf::new(rate, p.cutoff.0, FLAT_Q),
            Svf::new(rate, p.cutoff.0, p.resonance),
        ];
        self.over.reset();
        self.over.set(&[p.fold.clamp(0.0, 1.0)]);
        self.chest = [OnePole::new(rate, BODY); 2];
        self.formants = [
            Svf::new(rate, p.formants.0.0, FORMANT_Q),
            Svf::new(rate, p.formants.0.1, FORMANT_Q),
        ];
        self.after = [
            Svf::new(rate, p.after.0, p.after_q),
            Svf::new(rate, p.after.0, p.after_q),
        ];
        self.floor = OnePole::new(rate, p.floor);
    }

    /// One sample of this channel's voice, its oscillators at `hz`.
    /// When `peer` is given, copies filter coefficients already tuned for this sample.
    fn run(
        &mut self,
        p: &Patch,
        t: &Tuning,
        rate: f32,
        hz: f32,
        apart: (f32, f32),
        peer: Option<&Chain>,
    ) -> f32 {
        // What speaks.
        let mut saws = 0.0;
        for (saw, tuning) in self.saws.iter_mut().zip([1.0, apart.0, apart.1]) {
            saw.advance(rate, hz * tuning);
            saws += saw.saw();
        }
        self.carrier.advance(rate, hz);
        self.modulator.advance(rate, hz * p.ratio);
        let fed = sin_turns(self.modulator.turns() + p.feedback.max(0.0) / TAU * self.fed);
        self.fed = fed;
        let sine = sin_turns(self.carrier.turns() + t.index / TAU * fed);
        let spoken = lerp(saws / 3.0, sine, p.blend.clamp(0.0, 1.0));
        let breath = p.noise.max(0.0) * self.hiss.high(self.noise.sample());

        // The mouth's filter.
        let [flat, peaked] = &mut self.low;
        if let Some(other) = peer {
            let [of, op] = &other.low;
            flat.tuned_as(of);
            peaked.tuned_as(op);
        } else {
            flat.set(&[t.cutoff, FLAT_Q]);
            peaked.set(&[t.cutoff, p.resonance]);
        }
        let low = peaked.outputs(flat.outputs(spoken + breath).low).low;

        // The drive, and the body under it, clean.
        let driven = self.over.run(low * p.drive.max(0.0));
        let [c1, c2] = &mut self.chest;
        let chest = c2.run(c1.run(low));

        // The throat, over the driven sound. (A band-pass of this form is as
        // loud as its Q at its centre: divided out, each is as loud as the
        // sound there.)
        let mut throat = 0.0;
        if let Some(other) = peer {
            for (formant, of) in self.formants.iter_mut().zip(&other.formants) {
                formant.tuned_as(of);
                throat += formant.outputs(driven).band / FORMANT_Q;
            }
        } else {
            for (formant, centre) in self.formants.iter_mut().zip(t.centres) {
                formant.set(&[centre, FORMANT_Q]);
                throat += formant.outputs(driven).band / FORMANT_Q;
            }
        }
        let voiced = driven + p.body.max(0.0) * chest + t.vowel * VOWEL * throat;

        // The filter after it, and its ceiling.
        let [first, second] = &mut self.after;
        if let Some(other) = peer {
            let [oa, _] = &other.after;
            first.tuned_as(oa);
            second.tuned_as(oa);
        } else {
            first.set(&[t.after, p.after_q]);
            second.tuned_as(first);
        }
        let after = second.outputs(first.outputs(voiced).low).low;
        ceiling(self.floor.high(after))
    }
}

/// The voice.
#[derive(Clone)]
pub struct Wobble {
    rate: f32,
    patch: Patch,
    /// The two channels' players, and the sides' high-pass (eight poles: a
    /// detuned pair's bottom does not reach under it).
    chains: [Chain; 2],
    wide: [Svf; 4],
    sub: Phase,
    /// The note's frequency as it sounds now, where it began, and where it is going.
    hz: Smoother,
    base: f32,
    to: f32,
    glide: f32,
    glide_left: u32,
    /// The note's gesture as it is now, and which gesture it is.
    gesture: Smoother,
    how: Mouth,
    /// How far the mouth opens and how loud the note is.
    far: f32,
    /// Frames into the note, the frames it is held, and the frames its
    /// mouth moves over (independent of a hold extended by a bend).
    at: u64,
    len: u64,
    mouth_len: u64,
    /// Whether a note is held, and the level it is heard at.
    held: bool,
    level: Smoother,
    release: Smoother,
    /// What plays it from outside ([`Wobble::express`]): the mouth added to
    /// the gesture, the pitch offset (a ratio) and the level.
    driven: f32,
    push: f32,
    gain: f32,
    /// The mouth as last heard, what is added to it while a change of its
    /// driver is crossfaded (falling to nothing), and whether one is asked.
    mouth: f32,
    handed: f32,
    handing: bool,
    /// How much louder the mouth makes the voice now ([`Patch::open`]).
    lift: Smoother,
    /// Precomputed patch/rate ratios so `sample` avoids redundant transcendentals.
    octave_scale: f32,
    unison: [f32; 2],
    apart: (f32, f32),
    handoff_fall: f32,
    cutoff_log: (f32, f32),
    formants_log: [(f32, f32); 2],
    after_log: (f32, f32),
    /// How much of its sub is its own to play ([`Wobble::share`]).
    under: f32,
}

crate::restore_copy!(Patch, Mouth, Shaper);
crate::restore_fields!(Chain {
    saws,
    carrier,
    modulator,
    fed,
    noise,
    hiss,
    low,
    over,
    chest,
    formants,
    after,
    floor
});

/// All of another one's state, in place (allocating nothing): it sounds on as that does.
impl crate::Restore for Wobble {
    fn restore(&mut self, made: &Self) {
        let Wobble {
            rate,
            patch,
            chains,
            wide,
            sub,
            hz,
            base,
            to,
            glide,
            glide_left,
            gesture,
            how,
            far,
            at,
            len,
            mouth_len,
            held,
            level,
            release,
            driven,
            push,
            gain,
            mouth,
            handed,
            handing,
            lift,
            octave_scale,
            unison,
            apart,
            handoff_fall,
            cutoff_log,
            formants_log,
            after_log,
            under,
        } = made;
        self.chains.restore(chains);
        (self.rate, self.patch, self.wide, self.sub) = (*rate, *patch, *wide, *sub);
        (self.hz, self.base, self.to) = (*hz, *base, *to);
        (self.glide, self.glide_left) = (*glide, *glide_left);
        (self.gesture, self.how, self.far) = (*gesture, *how, *far);
        (self.at, self.len, self.mouth_len) = (*at, *len, *mouth_len);
        (self.held, self.level, self.release) = (*held, *level, *release);
        (self.driven, self.push, self.gain) = (*driven, *push, *gain);
        (self.mouth, self.handed, self.handing) = (*mouth, *handed, *handing);
        (self.lift, self.octave_scale, self.unison) = (*lift, *octave_scale, *unison);
        (self.apart, self.handoff_fall) = (*apart, *handoff_fall);
        (self.cutoff_log, self.formants_log) = (*cutoff_log, *formants_log);
        (self.after_log, self.under) = (*after_log, *under);
    }
}

/// Frames a note let go of before its attack has spoken still sound, so a
/// note of one frame is heard: three of its level's time constants.
const ATTACK_HEARD: f32 = 3.0 * SPEAK;

impl Wobble {
    pub fn new(rate: f32, patch: Patch) -> Wobble {
        let mut made = Wobble {
            rate,
            patch,
            chains: SEEDS.map(|seed| Chain::new(rate, &patch, seed)),
            wide: [Svf::new(rate, WIDE_FROM, FLAT_Q); 4],
            sub: Phase::default(),
            hz: Smoother::new(rate, GLIDE, 55.0),
            base: 55.0,
            to: 55.0,
            glide: 1.0,
            glide_left: 0,
            gesture: Smoother::new(rate, FOLLOW, 0.0),
            how: Mouth::Shut,
            far: 0.0,
            at: 0,
            len: 1,
            mouth_len: 1,
            held: false,
            level: Smoother::new(rate, SPEAK, 0.0),
            release: Smoother::new(rate, LET_GO, 0.0),
            driven: 0.0,
            push: 1.0,
            gain: 1.0,
            mouth: 0.0,
            handed: 0.0,
            handing: false,
            lift: Smoother::new(rate, FOLLOW, 1.0),
            octave_scale: 1.0,
            unison: [1.0; 2],
            apart: (1.0, 1.0),
            handoff_fall: (-1.0 / (HANDOFF * rate)).exp(),
            cutoff_log: (1.0, 0.0),
            formants_log: [(1.0, 0.0); 2],
            after_log: (1.0, 0.0),
            under: 1.0,
        };
        made.tune();
        made
    }

    /// The note as played from outside, from the next sample: `mouth` added
    /// to its gesture (sample-true: -1 shuts an open gesture, 1 opens a shut
    /// one); `pitch` semitones from where it is (a bend of its own); `gain`
    /// its level.
    pub fn express(&mut self, mouth: f32, pitch: f32, gain: f32) {
        self.driven = if mouth.is_finite() {
            mouth.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        self.push = if pitch.is_finite() {
            2f32.powf(pitch.clamp(-24.0, 24.0) / 12.0)
        } else {
            1.0
        };
        self.gain = if gain.is_finite() {
            gain.clamp(0.0, 16.0)
        } else {
            1.0
        };
    }

    /// What drives the mouth changes from the next sample (a note takes the
    /// voice over, a note is let go): the change is crossfaded from the mouth
    /// as it is, the difference falling with a time constant of [`HANDOFF`]
    /// seconds.
    pub fn handoff(&mut self) {
        self.handing = true;
    }

    /// Its patch is `patch` from the next sample: it sounds on, nothing in it
    /// starts again.
    pub fn set(&mut self, patch: Patch) {
        if patch.floor != self.patch.floor {
            for c in &mut self.chains {
                c.floor.set(&[patch.floor]);
            }
        }
        for c in &mut self.chains {
            c.over.set(&[crate::unit(patch.fold)]);
        }
        self.patch = patch;
        self.tune();
    }

    /// What its patch says, as [`Wobble::run_stereo`] reads it.
    fn tune(&mut self) {
        let p = &self.patch;
        let log_pair = |shut: f32, open: f32| {
            let s = shut.max(1.0);
            (s, (open.max(1.0) / s).log2())
        };
        let half = 0.5 * p.unison / 1200.0;
        let apart = (p.detune / 1200.0).exp2();
        let ((shut_a, shut_b), (open_a, open_b)) = p.formants;
        self.octave_scale = p.octave.exp2();
        self.unison = [(-half).exp2(), half.exp2()];
        self.apart = (apart, 1.0 / apart);
        self.cutoff_log = log_pair(p.cutoff.0, p.cutoff.1);
        self.formants_log = [log_pair(shut_a, open_a), log_pair(shut_b, open_b)];
        self.after_log = log_pair(p.after.0, p.after.1);
    }

    /// Clears every bit of state in place (allocating nothing): as made,
    /// its patch as it is now.
    pub fn reset(&mut self) {
        let (p, rate) = (self.patch, self.rate);
        for (c, seed) in self.chains.iter_mut().zip(SEEDS) {
            c.reset(rate, &p, seed);
        }
        self.wide = [Svf::new(rate, WIDE_FROM, FLAT_Q); 4];
        self.sub = Phase::default();
        self.hz = Smoother::new(rate, GLIDE, 55.0);
        (self.base, self.to, self.glide, self.glide_left) = (55.0, 55.0, 1.0, 0);
        self.gesture = Smoother::new(rate, FOLLOW, 0.0);
        (self.how, self.far, self.at, self.len, self.mouth_len) = (Mouth::Shut, 0.0, 0, 1, 1);
        self.held = false;
        self.level = Smoother::new(rate, SPEAK, 0.0);
        self.release = Smoother::new(rate, LET_GO, 0.0);
        (self.driven, self.push, self.gain) = (0.0, 1.0, 1.0);
        (self.mouth, self.handed, self.handing) = (0.0, 0.0, false);
        self.lift = Smoother::new(rate, FOLLOW, 1.0);
        self.under = 1.0;
    }

    /// It plays so much of its sub (1: all of it), where another plays the rest.
    pub fn share(&mut self, of: f32) {
        self.under = of;
    }

    pub fn patch(&self) -> &Patch {
        &self.patch
    }

    /// The mouth as last heard, 0 shut to 1 open.
    pub fn mouth(&self) -> f32 {
        self.mouth
    }

    /// A note of `hz` played as hard as `vel` (0..1) for `hold` frames,
    /// its mouth moving as `mouth` says over those frames. It takes over
    /// from a note that sounds; from silence it starts on its pitch.
    pub fn play(&mut self, mouth: Mouth, hz: f32, vel: f32, hold: u64) {
        let (low, top) = (crate::hz(Patch::RANGE.0), crate::hz(Patch::RANGE.1));
        let hz = if hz.is_finite() {
            hz.clamp(low, top)
        } else {
            low
        };
        if !self.sounds() {
            self.hz.set(hz);
        }
        self.base = hz;
        self.to = hz;
        self.glide = 1.0;
        self.glide_left = 0;
        let many = matches!(
            mouth,
            Mouth::TwoWubs | Mouth::SlowToFast | Mouth::FastToSlow
        );
        let short = (hold as f32) < QUICKEST * self.rate;
        self.how = if many && short { Mouth::Wub } else { mouth };
        self.far = crate::unit(vel);
        (self.at, self.len, self.mouth_len) = (0, hold.max(1), hold.max(1));
        self.held = true;
    }

    /// A node's note of `hz` played as hard as `vel` (0..1), its mouth moving
    /// as `mouth` says over `span` frames (its written length: a hint for
    /// the gesture alone), landing `elapsed` frames into it (a late start:
    /// the gesture from there). Held until [`Wobble::let_go`], whatever its
    /// span. It takes over from a note that sounds; from silence it starts on
    /// its pitch.
    pub fn start(&mut self, mouth: Mouth, hz: f32, vel: f32, span: u64, elapsed: u64) {
        self.play(mouth, hz, vel, span);
        let span = span.max(1);
        (self.at, self.len, self.mouth_len) = (elapsed.min(span), u64::MAX, span);
    }

    /// A node's note let go: it falls silent in a moment, but not before its
    /// attack has spoken (a note of one frame is heard).
    pub fn let_go(&mut self) {
        let attack = (ATTACK_HEARD * self.rate) as u64;
        self.len = self.at.max(attack.min(self.len));
        self.held = self.at < self.len;
        self.glide_left = 0;
    }

    /// Slides the sounding note to `to` semitones from where it began
    /// (0: back there) over `over` samples, without restarting its
    /// mouth or level envelope.
    pub fn bend(&mut self, to: f32, over: u64) {
        if !self.held || !to.is_finite() {
            return;
        }
        let (low, top) = (crate::hz(Patch::RANGE.0), crate::hz(Patch::RANGE.1));
        let target = (self.base * (to.clamp(-24.0, 24.0) / 12.0).exp2()).clamp(low, top);
        let over = u32::try_from(over).unwrap_or(u32::MAX).max(1);
        let current = self.hz.value().clamp(low, top);
        self.glide = (target / current).powf(1.0 / over as f32);
        self.glide_left = over;
        self.to = target;
        self.len = self
            .len
            .max(self.at.saturating_add(u64::from(over)).saturating_add(1));
    }

    /// Whether anything is heard of it still.
    pub fn sounds(&self) -> bool {
        self.held || self.level.value() > SILENT
    }

    /// Whether it has fallen to exact silence: a sample changes nothing
    /// (nothing moves while nothing sounds) until it is played.
    pub fn quiet(&self) -> bool {
        !self.held && self.level.value() == 0.0 && self.release.value() == 0.0
    }

    /// The note is let go: it falls silent in a moment.
    pub fn choke(&mut self) {
        self.held = false;
        self.glide_left = 0;
    }

    /// The next sample, both channels in one: their mean.
    pub fn run(&mut self) -> f32 {
        let (l, r) = self.run_stereo();
        0.5 * (l + r)
    }

    /// The next sample, left and right: the same under [`WIDE_FROM`].
    pub fn run_stereo(&mut self) -> (f32, f32) {
        if self.held {
            self.at += 1;
            self.held = self.at < self.len;
        }
        // (Speaking is quick and letting go slower: one follower each,
        // the one that is nearer silence heard.)
        let target = if self.held {
            0.35 + 0.65 * self.far
        } else {
            0.0
        };
        let level = if self.held {
            let level = self.level.next(target);
            self.release.set(level);
            level
        } else {
            let level = self.release.next(0.0);
            self.level.set(level);
            level
        };
        if level <= SILENT && !self.held {
            // (Let go to exact zero: nothing moves until it is played, so
            // not running it is the same as running it.)
            self.level.set(0.0);
            self.release.set(0.0);
            return (0.0, 0.0);
        }
        let p = self.patch;
        let mouth = self.mouth_now();
        let note = if self.glide_left > 0 {
            let (low, top) = (crate::hz(Patch::RANGE.0), crate::hz(Patch::RANGE.1));
            self.glide_left -= 1;
            let next = if self.glide_left == 0 {
                self.to
            } else {
                (self.hz.value() * self.glide).clamp(low, top)
            };
            self.hz.set(next);
            next
        } else {
            self.hz.next(self.to)
        };
        let note = note * self.push;
        let hz = note * self.octave_scale;

        // (A frequency between two is their geometric middle: half open is
        // half way in pitch.)
        let between = |(base, log_ratio): (f32, f32)| base * (mouth * log_ratio).exp2();
        let [fa, fb] = self.formants_log;
        let nyquist = 0.45 * self.rate;
        let tuning = Tuning {
            cutoff: between(self.cutoff_log).min(nyquist),
            centres: [between(fa).min(nyquist), between(fb).min(nyquist)],
            after: between(self.after_log).min(nyquist),
            index: lerp(p.index.0, p.index.1, mouth),
            vowel: lerp(
                p.throat.clamp(0.0, 1.0),
                1.0,
                p.talk.clamp(0.0, 1.0) * mouth,
            ),
        };
        let [unison_l, unison_r] = self.unison;
        let [left, right] = &mut self.chains;
        let a = left.run(&p, &tuning, self.rate, hz * unison_l, self.apart, None);
        let b = right.run(
            &p,
            &tuning,
            self.rate,
            hz * unison_r,
            self.apart,
            Some(&*left),
        );
        let (middle, side) = (0.5 * (a + b), 0.5 * (a - b));
        let side = self.wide.iter_mut().fold(side, |x, w| w.outputs(x).high);

        // The sub, the same in both channels.
        self.sub.advance(self.rate, note);
        let turns = self.sub.turns();
        let sub =
            0.35 * p.sub * (sin_turns(turns) + p.warmth * sin_turns(2.0 * turns)) * self.under;
        let level = level * self.gain * p.level;
        // (The open mouth's lift smoothed: a mouth that steps does not step
        // the level with it.)
        let voice = VOICE * self.lift.next(1.0 + p.open.max(0.0) * mouth);
        let middle = (voice * middle + sub) * level;
        let side = voice * side * level;
        (
            p.makeup * ceiling(middle + side),
            p.makeup * ceiling(middle - side),
        )
    }

    /// The mouth this sample: the gesture (smoothed) plus what drives it from
    /// outside, held between shut and open; a change of driver crossfaded
    /// from the mouth as it was.
    fn mouth_now(&mut self) -> f32 {
        let along = self.at as f32 / self.mouth_len as f32;
        let gesture = self.gesture.next(self.how.at(along) * self.far);
        let asked = gesture + self.driven;
        if self.handing {
            self.handed = self.mouth - asked;
            self.handing = false;
        }
        self.handed *= self.handoff_fall;
        if self.handed.abs() < 1e-6 {
            self.handed = 0.0;
        }
        self.mouth = (asked + self.handed).clamp(0.0, 1.0);
        self.mouth
    }
}
