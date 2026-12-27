//! The metal guitar: waveguide strings, played one way, as a song's node
//! plays them ([`Guitar::start`] a note for its occurrence,
//! [`Guitar::release`] it, [`Guitar::express_string`] its own values, and
//! [`Guitar::run_takes`] each take dry), with palm muting, strummed chords,
//! slides and vibrato, the strokes of both hands ([`Touch`]: down and up
//! strokes, tremolo picking, fingerstyle, dead strokes, harmonics and
//! bends), and double-tracking: two takes of the part, the second a little
//! late and a few cents off. The rig ([`Rig`]: an [`Amp`] into a [`Cab`],
//! set by a [`Voicing`]) is after it, not in it: a take a side. Two takes
//! that differ are what make a pair of guitars wide; the same take twice
//! sums to the middle.
//!
//! The strings are steel: stiff, their upper partials sharp. Into an amp
//! (or with [`Patch::pickup`]) a magnetic pickup hears them, from its
//! place along them and through its coil's resonance; a harder stroke is
//! a sharper, brighter one, never just a louder one.

use crate::amp::{Amp, Cab};
use crate::combine::Series;
use crate::filter::{Biquad, OnePole};
use crate::noise::White;
use crate::part::Part as _;
use crate::string::KsString;

/// How a rig's amp and cab are set: [`Amp`]'s knobs and [`Cab`]'s mic.
/// The tone stack's `bass`, `mid` and `treble` and the power amp's
/// `presence` are knobs 0..1, noon at 0.5 (past the ends is the end);
/// `tight` sets the amp's low cut and the cab's box with it (a tight amp
/// is played into a closed back): the box resonates at 45 Hz plus 90
/// times `tight`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Voicing {
    pub gain: f32,
    pub tight: f32,
    /// An overdrive pedal in front of the amp: the dB it lifts what is
    /// over 720 Hz above the string's low end ([`Amp`]), 0 for no pedal.
    pub boost: f32,
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub presence: f32,
    pub mic: f32,
    /// How much of the cone's upper-mid peak the cab has, 1 all of it.
    pub cone: f32,
    /// How hard the power amp is driven: past about 0.7 it clips flat what
    /// the tone stack has shaped ([`Amp`]).
    pub master: f32,
    pub level: f32,
}

impl Voicing {
    /// High-gain rhythm: tight below, the mids a little under noon, the
    /// cab miked toward the cone's centre so the pick's bite comes
    /// through.
    /// The rig's parameter values for this voicing: the amp's, then the
    /// cab's (its box resonance follows how tight the amp is).
    pub fn values(&self) -> [f32; 12] {
        let unit = crate::unit;
        [
            unit(self.gain),
            unit(self.tight),
            self.boost.clamp(0.0, 24.0),
            unit(self.bass),
            unit(self.mid),
            unit(self.treble),
            unit(self.presence),
            unit(self.master),
            self.level.clamp(0.0, 2.0),
            unit(self.mic),
            self.cone.clamp(-1.0, 1.0),
            45.0 + 90.0 * unit(self.tight),
        ]
    }

    pub const RHYTHM: Voicing = Voicing {
        gain: 0.2,
        tight: 0.55,
        boost: 0.0,
        bass: 0.8,
        mid: 0.59,
        treble: 0.53,
        presence: 0.0,
        mic: 0.6,
        cone: 0.0,
        master: 0.5,
        level: 1.57,
    };
    /// Downtuned thall: saturated, with an overdrive pedal in front
    /// (`boost`) and everything under 83 Hz cut before the drive: the
    /// bass and the kick own the bottom octave. The string's low end
    /// reaches the drive well under its pick and its upper harmonics (or
    /// it clips first and smears every chug); the stack leaves the low
    /// mids where the pick's 1.5 to 4 kHz are, and the cab's box is tight.
    /// A muted low string is a thump with a hard, bright edge on it.
    pub const HEAVY: Voicing = Voicing {
        gain: 0.75,
        tight: 0.48,
        boost: 12.0,
        bass: 0.0,
        mid: 0.37,
        treble: 0.29,
        presence: 0.23,
        mic: 0.85,
        cone: 0.93,
        master: 0.5,
        level: 0.92,
    };
    /// A very low string, huge and tight: the lowest octave cut before the
    /// drive, or it clips first and smears every chug; the low end is the
    /// bass's and the kick's. Mids scooped after, the mic off the cone.
    pub const LOW: Voicing = Voicing {
        gain: 0.3,
        tight: 0.5,
        boost: 0.0,
        bass: 0.85,
        mid: 0.27,
        treble: 0.45,
        presence: 0.18,
        mic: 0.3,
        cone: -1.0,
        master: 0.5,
        level: 1.58,
    };
    /// A baritone or an 8-string doubled, huge and tight: the lowest
    /// octave cut before the drive, the mic off the cone's centre where its
    /// upper mids dip; the low end under it is the bass's and the kick's.
    pub const WIDE: Voicing = Voicing {
        gain: 0.6,
        tight: 0.55,
        boost: 0.0,
        bass: 0.04,
        mid: 0.58,
        treble: 0.51,
        presence: 0.39,
        mic: 0.25,
        cone: -0.92,
        master: 0.5,
        level: 1.54,
    };
    /// Djent: everything under the low mids cut before the drive, mids
    /// forward after it. Dry, hard, all pick and no boom.
    pub const TIGHT: Voicing = Voicing {
        gain: 0.5,
        tight: 0.72,
        boost: 0.0,
        bass: 0.37,
        mid: 0.69,
        treble: 0.14,
        presence: 0.49,
        mic: 0.5,
        cone: 1.0,
        master: 0.5,
        level: 1.3,
    };
    /// Sludge and doom: all the gain there is into a loose low end, the
    /// mic at the cone's edge. Woolly, slow to stop.
    pub const LOOSE: Voicing = Voicing {
        gain: 0.9,
        tight: 0.12,
        boost: 0.0,
        bass: 0.42,
        mid: 0.97,
        treble: 0.59,
        presence: 0.06,
        mic: 0.2,
        cone: -0.35,
        master: 0.5,
        level: 1.33,
    };
    /// The scooped sound of death metal's old records: the bass up
    /// and the mid knob nearly all the way down after the drive, off a cone
    /// that adds no edge of its own.
    pub const SCOOPED: Voicing = Voicing {
        gain: 0.65,
        tight: 0.45,
        boost: 0.0,
        bass: 0.85,
        mid: 0.2,
        treble: 0.5,
        presence: 0.16,
        mic: 0.55,
        cone: -0.2,
        master: 0.5,
        level: 1.54,
    };
    /// A singing lead: mids forward, less tight.
    pub const LEAD: Voicing = Voicing {
        gain: 0.35,
        tight: 0.3,
        boost: 0.0,
        bass: 0.32,
        mid: 0.72,
        treble: 0.62,
        presence: 0.1,
        mic: 0.55,
        cone: 0.1,
        master: 0.5,
        level: 1.28,
    };
    /// An electric bass into a bass amp: nothing cut under it (the low
    /// string's fundamental is the band's floor), a little drive that
    /// only a hard note reaches into, the stack's bass and mids up, and a
    /// big closed box resonating at 45 Hz, miked off the cone. Played
    /// softly it is round; played hard it growls at 1.5 to 4 kHz over a
    /// low end that stays where it was.
    pub const BASS: Voicing = Voicing {
        gain: 0.03,
        tight: 0.0,
        boost: 0.0,
        bass: 0.7,
        mid: 0.65,
        treble: 0.5,
        presence: 0.3,
        mic: 0.35,
        cone: 0.6,
        master: 1.0,
        level: 0.64,
    };
}

/// An amp into a cab ([`Amp`], [`Cab`]): the metal guitar's chain. Set it
/// with [`Voicing::values`]; [`rig`] makes one so set.
pub type Rig = Series<Amp, Cab>;

/// A rig at `rate` set to `voicing`.
pub fn rig(rate: f32, voicing: Voicing) -> Rig {
    let mut r = Series(Amp::new(rate), Cab::new(rate));
    r.set(&voicing.values());
    r
}

/// How a [`Guitar`] plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch {
    /// 0 dull .. 1 bright: the string, how hard it is picked, and what
    /// hears it: off a body, a low-pass from 400 Hz at 0 to 13 kHz at 1
    /// (so a low note is as dark as a high one: a string's own loop
    /// filter darkens per pass, which leaves a low note's top ringing); a
    /// magnetic pickup's coil, its resonance from 2.2 kHz and a Q of 1.2
    /// at 0 to 4.5 kHz and 2.8 at 1.
    pub bright: f32,
    /// Steel's stiffness: the inharmonicity B ([`KsString::stiffen`]) of
    /// the reference open A string (110 Hz). Other gauges scale with
    /// core diameter to the fourth; stopping a string at the twelfth
    /// fret quadruples its B. 0: none.
    pub stiff: f32,
    /// Where the magnetic pickup sits, as a part of the string from the
    /// bridge: 0.065 a bridge pickup (thin, bright) .. 0.28 a neck one
    /// (round). It is a humbucker: two coils side by side ([`COILS`]), each
    /// hearing the string's speed over it ([`KsString::pickup`]). A guitar
    /// into an amp, or one with `pickup`, is heard so.
    pub place: f32,
    /// How slowly the pick lets the string go, against a guitar's plectrum
    /// ([`KsString::plectrum`]); 0: at once.
    pub slip: f32,
    /// What the strings wear off their top, in dB a second at 1 kHz
    /// ([`KsString::wear`]): round-wound steel some 8.
    pub wear: f32,
    /// Seconds an open note rings.
    pub ring: f32,
    /// Notes held shorter than this many seconds are palm-muted: picked as
    /// hard, with the hand on the strings by the bridge, so the top of the
    /// note dies in a few periods and what is left is short and low.
    pub palm: f32,
    /// Under a pickup, how hard the palm presses on a muted note: what it leaves of each
    /// pass along the string is below about this many Hz. 250 is a heavy
    /// hand (a thud), 800 a chug, 2500 a light one (the note short but
    /// open: fast picking).
    pub mute: f32,
    /// What hears the strings. A magnetic pickup: a pick is a pulse
    /// ([`KsString::pulse`]), a palm mute is a hand on the string
    /// (`mute`), a chug stopped into an amp is stopped at once, and this
    /// player's own timing and tuning are in it. Or the air off a body
    /// ([`KsString::pick`]: level all the way up, a muted note a darker
    /// and shorter one, played as written): a harpsichord, an acoustic,
    /// and the guitars voiced before there was a pickup, which keep
    /// their sound.
    pub pickup: bool,
    /// The amp and cab, or `None` for a clean (dry) guitar.
    pub voicing: Option<Voicing>,
    /// A second string an octave up at this level (0 for none).
    pub octave: f32,
    /// Double-tracking: the second take is this many cents off (0: one
    /// take, in the middle).
    pub double: f32,
    /// Seconds the second take lags the first (it varies a little per
    /// note, as a player's does).
    pub late: f32,
    /// Seconds between the strings of a chord struck at once: a
    /// downstroke goes from the lowest string to the highest, an
    /// upstroke ([`Touch::Up`]) from the highest to the lowest.
    pub strum: f32,
    /// Vibrato rate (Hz) and depth (semitones), coming in as a note is
    /// held: from `vibrato_in.0` seconds after its strike, reached over
    /// `vibrato_in.1` more.
    pub vibrato: (f32, f32),
    pub vibrato_in: (f32, f32),
    /// 0..1, how much of a hand there is in the vibrato. 0: every note's is
    /// the same, as far under its pitch as over. 1: a fretting finger's,
    /// which can only stretch the string, so the pitch leans up from its
    /// note and back; and no two notes' are as fast, as wide or as soon.
    pub hand: f32,
    /// Seconds a legato note slides from the last (0: no slides).
    pub glide: f32,
    /// A new strike stops what the last left ringing (one fretting hand on
    /// a riff), instead of letting each note ring out its hold.
    pub choke: bool,
    /// A lead's hand: a picked note struck hard is bent up into from under
    /// it, from a semitone under over 0.55 of full velocity and from two
    /// over 0.75, rising into the note as a legato note slides (`glide`'s
    /// time; none without a glide).
    pub scoop: bool,
    /// One course: a single string, every strike stopping what it rang, the
    /// latest note of a sample the one that sounds (a lead's line).
    pub single: bool,
    /// Under a pickup, the dB between the softest stroke and the hardest,
    /// evenly in decibels: how far a hand easing off rolls back what
    /// reaches the amp, as a volume knob does. An amp with more gain needs
    /// more of it before it cleans up; a clean guitar needs less; 0 is none
    /// (no dynamics: every velocity struck full). Velocity 0 strikes
    /// nothing, whatever it is.
    pub touch: f32,
    /// Under a pickup, the seconds a tremolo's pick lies on the ringing
    /// string before it lets go ([`KsString::brush`]; at most 10 ms). 0: a
    /// stroke takes its part of the old wave at once.
    pub contact: f32,
    pub gain: f32,
}

impl Patch {
    /// A doubled high-gain rhythm guitar.
    pub const RHYTHM: Patch = Patch {
        bright: 0.8,
        stiff: 1e-4,
        place: 0.065,
        slip: 1.0,
        wear: 0.0,
        ring: 3.0,
        palm: 0.2,
        mute: 400.0,
        pickup: false,
        voicing: Some(Voicing::RHYTHM),
        octave: 0.0,
        double: 4.0,
        scoop: false,
        single: false,
        touch: 30.0,
        contact: 0.0,
        late: 0.007,
        strum: 0.004,
        vibrato: (0.0, 0.0),
        vibrato_in: (0.35, 0.5),
        hand: 0.0,
        glide: 0.0,
        choke: true,
        gain: 1.0,
    };
}

/// What the hands do with a note: how the picking hand strikes it and
/// what the fretting hand does with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    /// Picked and held: a note as [`Guitar::start`] plays it. The stroke
    /// is a downstroke: the pick is driven through the string toward the
    /// floor and the body with the weight of the arm, and a chord's
    /// strings are struck from the lowest to the highest.
    Picked,
    /// A dead stroke: the fretting hand lies across the string without
    /// pressing it to a fret, and the pick strikes it. The fingers take
    /// every partial at once, so there is the pick and a thud and no note
    /// to speak of: what a riff's picking hand plays between its notes.
    Dead,
    /// A harmonic: the string two octaves under the note is picked with a
    /// finger on it a quarter of the way along (where the string cannot
    /// hold that low, the string an octave under, touched at its middle),
    /// and rings what stands still there.
    Harmonic,
    /// Not picked: the string that sounds the note is pushed across the
    /// fret (or let back, or its pitch taken down by a bar or a pedal, as
    /// far under the open string as that goes) until it sounds this many
    /// semitones higher (lower, below zero; [`Touch::FAR`] at most), in
    /// the time the stroke lasts, evenly. With no string sounding the
    /// note, it is picked first.
    Bend(i8),
    /// As [`Touch::Bend`], with the finger moving along the neck: the
    /// pitch goes fret by fret, a semitone at a time.
    Slide(i8),
    /// An upstroke: the pick comes back up through the string. The
    /// string is pulled the other way, so the wave it is let go with is
    /// the downstroke's turned over (a pickup's pulse of the other sign:
    /// an amp's stages are not the same both ways); the hand lifts without the
    /// arm's weight, so it lands softer ([`UP_FORCE`]); only the pick's
    /// tip catches the string on its way out, so it is let go sharper
    /// ([`UP_TIP`]); and a chord's strings are struck from the highest to
    /// the lowest.
    Up,
    /// A stroke of tremolo picking: the picking hand going down and up
    /// through a string the fretting hand holds. The note is one stroke,
    /// and when the strokes fall is the player's: a tremolo is a row of
    /// such notes, each lasting to the next, as fast as the song has
    /// them. The hand goes the other way at each (down at the first
    /// after any other stroke; a chord's strings by one stroke, strummed
    /// down and up); it is off the strings, so the stroke is open
    /// however short it is (never palm-muted, [`Patch::palm`]) and the
    /// string is held until the next has landed, never stopped between
    /// two; and no two strokes are quite alike: each lands a little
    /// after its place, never the same little (so the strokes stay with
    /// the song: what is uneven does not add up), and a little harder
    /// or softer ([`UNEVEN`]). A note left longer than two strokes of a
    /// hand at its own speed ([`TREMOLO`] a second) is one nobody writes
    /// the strokes of: the hand goes on by itself for as long as it is
    /// held, and every string is let go when its note ends, wherever a
    /// stroke is.
    Tremolo,
    /// Fingerstyle: plucked with a fingertip, which is wide and soft
    /// where a pick is narrow and hard (the wave is let go rounder:
    /// [`FINGER_SOFT`]) and plucks further from the bridge
    /// ([`FINGER_AT`]), the string pulled as far aside as a pick takes
    /// it: there it takes less to pull it so far, so the note has less
    /// in it than a picked one.
    Finger,
    /// Palm-muted: the side of the picking hand rests on the string by
    /// the bridge as the pick strikes, regardless of note length: the
    /// bridge end of the string is damped, so each pass loses its top
    /// first and more of everything (a shorter sustain), and the pick
    /// pushes the string a little sharp, falling back as it settles.
    Muted,
}

/// How the picking hand sets a string going.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    Down,
    Up,
    Finger,
}

impl Way {
    fn of(touch: Touch) -> Way {
        match touch {
            Touch::Up => Way::Up,
            Touch::Finger => Way::Finger,
            _ => Way::Down,
        }
    }
}

impl Touch {
    /// The furthest a bend or a slide takes a string, in semitones: an
    /// octave. A guitar's strings hold that far under its lowest note.
    pub const FAR: i8 = crate::FAR;
}

/// A string on its way from one pitch to another ([`Touch::Bend`]).
#[derive(Clone, Copy)]
struct Glide {
    from: f32,
    /// Samples it takes, and those left.
    over: u32,
    left: u32,
    frets: bool,
}

impl Glide {
    /// Where a string gliding to `target` is: so much of the way (in pitch)
    /// as of its time is gone; a slide, the frets passed.
    fn at(&self, target: f32) -> f32 {
        let gone = 1.0 - self.left as f32 / self.over.max(1) as f32;
        let way = 12.0 * (target / self.from).log2();
        let at = if self.frets {
            (gone * way).trunc()
        } else {
            gone * way
        };
        self.from * 2f32.powf(at / 12.0)
    }
}

impl Patch {
    /// Its timing held to what a guitar can play (a strum's step, a second
    /// take's lag, a glide and a palm's time each under their longest, none
    /// below 0 or not finite), and one course one string (no octave string
    /// or second take to it): what a guitar is made with, whatever its
    /// fields say. (A node refuses a recipe these would change.)
    fn bounded(self) -> Patch {
        let held = |x: f32, most: f32| {
            if x.is_finite() {
                x.clamp(0.0, most)
            } else {
                0.0
            }
        };
        Patch {
            strum: held(self.strum, LONGEST_STRUM),
            late: held(self.late, LONGEST_LATE),
            glide: held(self.glide, LONGEST_GLIDE),
            palm: held(self.palm, LONGEST_PALM),
            vibrato_in: (held(self.vibrato_in.0, 4.0), held(self.vibrato_in.1, 4.0)),
            touch: held(self.touch, LOUDEST_TOUCH),
            hand: held(self.hand, 1.0),
            contact: held(self.contact, LONGEST_CONTACT),
            slip: held(self.slip, 4.0),
            wear: held(self.wear, 100.0),
            octave: if self.single { 0.0 } else { self.octave },
            double: if self.single { 0.0 } else { self.double },
            ..self
        }
    }
}

/// What the picking hand does otherwise than by itself at the next stroke
/// ([`Guitar::hold_pick`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    /// Where it strikes: -1 by the bridge (a quarter as far from it as by
    /// itself), 1 over the neck (four times).
    pub place: f32,
    /// How hard the pick is: -1 felt, 0 its own, 1 metal.
    pub hardness: f32,
    /// Seconds a note slurred to this one's string takes to get here: 0 a
    /// hammer or a pull; under 0 as the patch has it.
    pub slide: f32,
}

impl Pick {
    pub const OWN: Pick = Pick { place: 0.0, hardness: 0.0, slide: -1.0 };
}

/// One string of one take.
#[derive(Clone)]
struct Slot {
    ks: KsString,
    take: usize,
    /// Open frequency of this course (before take detuning).
    nut: f32,
    /// The note it was struck for, its owner (a node's occurrence, or an
    /// old caller's [`Tag`]; none: none said), and the pitch it was struck
    /// at: what a bend of that note moves it from. A string's owner is the
    /// one authority on whose it is: a note's `Off` and its own values reach
    /// the strings it owns and no other.
    owner: Option<u64>,
    /// Let go (its note's `Off`, a choke): held by no one from that moment,
    /// though its hand is still damping it.
    released: bool,
    base: f32,
    hz: f32,
    /// Where a slide is heading.
    target: f32,
    ring: f32,
    vel: f32,
    palm: bool,
    /// Whether it was struck under the palm by habit; how much of the palm is
    /// asked for (under 0: the habit's), and how much lies on it now
    /// ([`Slot::laid`]).
    habit: bool,
    asked: f32,
    lies: f32,
    /// How its pick is held, how wide it is rocked (times its own; whether it
    /// is off its pitch by that), and how much of the amp's sound gets back
    /// into it, through what of it answers, and its last sample.
    pick: Pick,
    rock: f32,
    rocked: bool,
    feed: f32,
    howl: Biquad,
    last: f32,
    /// A dead stroke, and the node a harmonic is touched at (0: none).
    dead: bool,
    node: u32,
    /// How it is struck next, and how hard against `vel` (a tremolo's
    /// strokes are not all as hard).
    way: Way,
    force: f32,
    /// The hand goes on picking it by itself for as long as it is held.
    tremolo: bool,
    /// Its next stroke's pick lies on it before it lets go.
    brushed: bool,
    /// Which of the notes struck in this sample it is, until they are
    /// put in the order a strum strikes them.
    nth: Option<usize>,
    /// The pitch of the note it was struck for (its own, or the note an
    /// octave under it on a guitar strung in octaves, for which it is
    /// `over`): a stroke meets the notes' strings in the order of these.
    root: f32,
    over: bool,
    /// Samples until the hand's next stroke of a tremolo reaches it, if
    /// one is on its way: the string rings and is held meanwhile.
    again: Option<u32>,
    glide: Option<Glide>,
    /// Samples until it is picked (a strum or the late take), if waiting.
    wait: Option<u32>,
    /// Samples until the fretting hand lets go.
    hold: u64,
    /// How much of the string is heard: 1 until the hands stop it.
    open: f32,
    age: u64,
    /// Samples since it was struck, and the vibrato's phase.
    t: u32,
    vib: f32,
    /// This note's vibrato against its patch's: how fast, how wide, how
    /// soon ([`Patch::hand`]).
    own: [f32; 3],
    /// Entered late (after a seek): the samples of its onset it rings
    /// through unheard as it is struck, so none of the pick is heard again.
    aging: u32,
    /// Its note's own expression ([`Guitar::express_string`]): a pitch ratio, the
    /// ratio last tuned to, and a level.
    push: f32,
    pushed: f32,
    level: f32,
}

impl Slot {
    /// Whether its note holds it: struck (or about to be) and not let go.
    fn held(&self) -> bool {
        !self.released && (self.hold > 0 || self.wait.is_some())
    }

    /// Neither struck, held nor about to be, and rung out: a sample of it is
    /// nothing and changes nothing.
    fn idle(&self) -> bool {
        self.hold == 0 && self.wait.is_none() && self.again.is_none() && self.ks.level() < 1e-6
    }

    /// How much of the palm is to lie on it: what is asked, or by habit half
    /// of it on a muted note and none on another. (None under dead fingers,
    /// or on a harmonic.)
    fn palm_to_be(&self) -> f32 {
        match self.asked >= 0.0 {
            _ if self.dead || self.node > 0 => 0.0,
            true => self.asked,
            false if self.habit => 0.5,
            false => 0.0,
        }
    }

    /// What `lies` of the palm on it leaves: what is under this many Hz of
    /// each pass, and the seconds it rings. Half of it is the patch's own
    /// mute; from none to that and from that to all of it even steps are
    /// even ratios.
    fn laid(lies: f32, mute: f32, open: f32, muted: f32) -> (Option<f32>, f32) {
        let way = |from: f32, to: f32, x: f32| from * (to / from).powf(x);
        if lies <= 0.0 {
            (None, open)
        } else if lies <= 0.5 {
            let x = 2.0 * lies;
            (Some(way(20_000.0, mute, x)), way(open.max(muted), muted, x))
        } else {
            let x = 2.0 * lies - 1.0;
            (Some(way(mute, HEAVIEST * mute, x)), way(muted, HEAVIEST * muted, x))
        }
    }

    /// The partial of its note that the amp's sound sets going: the first
    /// from [`HOWLS`] Hz up.
    fn howls_at(hz: f32) -> f32 {
        hz * (HOWLS / hz.max(1.0)).ceil().max(1.0)
    }

    /// Put back as `made` is, silent, allocating nothing.
    fn restore(&mut self, made: &Slot) {
        let Slot {
            ks,
            nut,
            take,
            owner,
            released,
            base,
            hz,
            target,
            ring,
            vel,
            palm,
            habit,
            asked,
            lies,
            pick,
            rock,
            rocked,
            feed,
            howl,
            last,
            dead,
            node,
            way,
            force,
            tremolo,
            brushed,
            nth,
            root,
            over,
            again,
            glide,
            wait,
            hold,
            open,
            age,
            t,
            vib,
            own,
            aging,
            push,
            pushed,
            level,
        } = made;
        self.ks.restore(ks);
        self.nut = *nut;
        self.take = *take;
        self.owner = *owner;
        self.released = *released;
        self.base = *base;
        self.hz = *hz;
        self.target = *target;
        self.ring = *ring;
        self.vel = *vel;
        self.palm = *palm;
        (self.habit, self.asked, self.lies) = (*habit, *asked, *lies);
        (self.pick, self.rock, self.rocked) = (*pick, *rock, *rocked);
        (self.feed, self.howl, self.last) = (*feed, *howl, *last);
        self.dead = *dead;
        self.node = *node;
        self.way = *way;
        self.force = *force;
        self.tremolo = *tremolo;
        self.brushed = *brushed;
        self.nth = *nth;
        self.root = *root;
        self.over = *over;
        self.again = *again;
        self.glide = *glide;
        self.wait = *wait;
        self.hold = *hold;
        self.open = *open;
        self.age = *age;
        self.t = *t;
        self.vib = *vib;
        self.own = *own;
        self.aging = *aging;
        self.push = *push;
        self.pushed = *pushed;
        self.level = *level;
    }
}

/// Samples between retunings for slides and vibrato.
const RETUNE: u32 = 32;
/// Seconds of a note entered late that its string rings through unheard
/// as it is struck: long enough for a pick's onset to have rung away
/// (a string's highs are gone in a few dozen periods).
const LATE_AGING: f32 = 0.05;
/// Once the hands let a string go: the seconds what is left in it rings
/// (to -60 dB). And, where a hand stops a chug into an amp, the seconds
/// its sound takes to fall as far: a stopped string's last wave is still
/// on its way to the bridge, a period long, and an amp with 60 dB of gain
/// would play all of it and what follows; the hand (and the gate every
/// such rig has before the amp) takes it out at once, so a chug is over
/// before the next sixteenth at any tempo riffs are played at.
const STOP_RING: f32 = 0.06;
const STOP: f32 = 0.02;
/// The widest [`Patch::touch`] (dB).
const LOUDEST_TOUCH: f32 = 120.0;

/// A pickup's stroke from its velocity: `touch` dB from the softest to the
/// hardest, evenly in decibels (at 30, 0.9 is 3 dB under full, 0.6 12, 0.3
/// 21), so a hand that eases off cleans the amp up as a volume knob rolled
/// back does; a `touch` of 0 has no dynamics, every stroke full. Velocity 0
/// (or none that is a number) strikes nothing, whatever the `touch`.
fn stroke(vel: f32, touch: f32) -> f32 {
    if vel > 0.0 {
        10f32.powf(touch / 20.0 * (vel.min(1.0) - 1.0))
    } else {
        0.0
    }
}

/// How much harder a string heard off a body is picked at `hz` than at
/// 110 Hz, to sound as loud: about 1.8 dB an octave (what its loop and its
/// tone filter take from a higher note), from a quarter-octave under the
/// lowest guitar note up.
pub(crate) fn register(hz: f32) -> f32 {
    (hz.max(20.0) / 110.0).powf(0.3)
}

/// Seconds a stroke can land after its place in the bar, and the cents a
/// guitar can be off the next one.
const HUMAN: f32 = 0.004;
const TUNING: f32 = 4.0;
/// Seconds a palm-muted note's low partials ring under the hand (to -60
/// dB): 20 dB in a quarter of a second. (Three players' mutes on low
/// strings, on the direct signal: 240, 400 and 670 ms. EG-IPT, zenodo
/// 15205644; Guitar-TECHS, 14963133. The hardest hand of them is taken.)
const PALM_RING: f32 = 0.75;
/// How far each coil of a humbucker is from its middle, as a part of the
/// string (18 mm apart on 628).
const COILS: f32 = 0.015;
/// What the whole palm leaves of what half of it does (in Hz and seconds).
const HEAVIEST: f32 = 0.35;
/// Seconds the palm takes from nothing to all of it, where it is moved.
const PALM_MOVES: f32 = 0.02;
/// The amp's sound back in the string: the partial from this many Hz up
/// answers; how fast it grows with all of it (a second, against some 1 a
/// second that a string loses), and where it stops growing, against a
/// middling stroke.
const HOWLS: f32 = 330.0;
const HOWL_GROWS: f32 = 6.0;
const HOWL_FULL: f32 = 0.25;
/// A guitar that is not rocked by itself: how fast it is, and how wide for
/// each time over its own (semitones).
const ROCKS: (f32, f32) = (4.8, 0.15);
/// Fractional sharpness on a palm-muted attack (~+20 cents) and its
/// settling time in seconds.
const PALM_SHARP: f32 = 0.012;
const PALM_SHARP_T: f32 = 0.025;
/// Seconds a string rings under the fretting hand's fingers (a dead
/// stroke): the fingers lie on the middle of it, where every partial
/// moves, and it is still within a few periods.
const DEAD_RING: f32 = 0.05;
/// Where the pick lands, as a part of the string from the bridge, and how
/// far that moves from one stroke to the next.
const PICK_AT: f32 = 0.12;
/// The same on an electric: a little nearer (fitted to one player's open
/// strings, which are as full at 500 to 1000 Hz as under it).
const PLECTRUM_AT: f32 = 0.1;
const PICK_MOVES: f32 = 0.02;
/// How hard an upstroke lands against a downstroke of the same note.
pub const UP_FORCE: f32 = 0.8;
/// How much harder (sharper) the pick's tip lets a string go on an
/// upstroke, as a part of the whole range from soft to hard.
pub const UP_TIP: f32 = 0.1;
/// How much slower the string slides off a tremolo's pick, held at a slant
/// so that it gets through.
const SLANT: f32 = 1.4;
/// Where a fingertip plucks, as a part of the string from the bridge, and
/// how soft it is against the pick (the pick's hardness times this).
pub const FINGER_AT: f32 = 0.25;
pub const FINGER_SOFT: f32 = 0.2;
/// Strokes a second of tremolo picking, and how uneven a hand going that
/// fast is: each stroke comes this part of the time between two early or
/// late at most, and lands this part harder or softer.
pub const TREMOLO: f32 = 12.0;
pub const UNEVEN: f32 = 0.06;
/// The longest a strum's step, a second take's lag, a glide and a palm's
/// time may be (s): a patch's timing is held under these when it is made,
/// so no wait a string is given can overflow.
const LONGEST_STRUM: f32 = 0.25;
const LONGEST_LATE: f32 = 0.25;
const LONGEST_GLIDE: f32 = 2.0;
const LONGEST_PALM: f32 = 2.0;
const LONGEST_CONTACT: f32 = 0.01;
/// How firmly a pick lies on the string as it lets go ([`KsString::brush`]):
/// held in two fingertips, which take in more than they give back.
const GRIP: f32 = 0.6;
/// Strings per take.
pub const STRINGS: usize = 8;

/// Open strings from low to high. Standard fourths with the major third
/// before the top pair on guitars of six or more strings. `lowest` sets
/// the transposition of the whole neck.
pub fn open_hz(lowest: f32, strings: usize, course: usize) -> f32 {
    let third = strings >= 6 && course + 2 >= strings;
    let semis = 5.0 * course as f32 - if third { 1.0 } else { 0.0 };
    lowest * 2f32.powf(semis / 12.0)
}

/// For steel, B = π³ E d⁴ / (64 T L²). At E=200 GPa, L=648 mm and
/// T=70 N, a .016 inch core gives B≈9e-5. Use nominally balanced
/// tensions and an effective bending diameter (thousandths of an inch):
/// the wound strings carry extra mass without the wrap acting as solid
/// steel. These are estimates; the plain top three follow a .010 set.
/// At a fret the gauge and tension stay put: L_open/L = f/f_open.
fn stiffness(reference: f32, open: f32, stopped: f32) -> f32 {
    let gauge: f32 = match open {
        f if f < 95.0 => 17.0,
        f if f < 130.0 => 16.0,
        f if f < 175.0 => 14.0,
        f if f < 225.0 => 17.0,
        f if f < 285.0 => 13.0,
        _ => 10.0,
    };
    reference * (gauge / 16.0).powi(4) * (stopped / open).powi(2)
}

/// What a guitar goes by at every sample and never changes: how far a slide
/// comes from one retuning to the next, what a stopping hand leaves a sample,
/// where feedback stops growing, and how each take is tuned.
#[derive(Clone, Copy, Debug)]
struct Ways {
    slide: f32,
    stop: f32,
    howl_full: f32,
    tuning: [f32; 2],
}

/// A guitar: a bank of strings a take, each note its occurrence's.
/// Allocates only in [`Guitar::for_node`].
#[derive(Clone)]
pub struct Guitar {
    rate: f32,
    patch: Patch,
    /// The patch it was made with: what [`Guitar::voice`] moves from.
    made: Patch,
    /// Its lowest note, in Hz (its strings hold an octave under it, for
    /// a bend).
    lowest: f32,
    slots: Vec<Slot>,
    /// Keyboard scores specify a polyphony budget but no physical tuning.
    keys: bool,
    /// Each take's tone: off a body, a low-pass; heard by a magnetic
    /// pickup (`magnetic`), the coil's resonance.
    tone: [OnePole; 2],
    coil: [Biquad; 2],
    magnetic: bool,
    seed: u32,
    clock: u64,
    /// Notes struck since the last sample (they strum), and each one's
    /// pitch and whether it is struck on the way up.
    chord: u32,
    struck: Vec<(f32, bool)>,
    /// The picking hand going on by itself in a tremolo: samples until
    /// its next stroke (0: it is not picking one).
    next_stroke: u32,
    /// Which way the last stroke of a tremolo went (up, or down); none
    /// when the last stroke was no tremolo's.
    last_up: Option<bool>,
    /// This guitar's tuning against the pitch asked for (a ratio).
    tuning: f32,
    ways: Ways,
    /// How the pick is held at the next stroke; how hard the strings are
    /// driven into what follows, as asked and as it is.
    held_pick: Pick,
    push: f32,
    pushed: f32,
    /// How late the second take is varies per note.
    jitter: White,
    /// Strings taken from another note while it sounded, since last asked.
    stolen: u32,
    /// Nothing sounds and nothing will until it is played: every filter
    /// is at exact zero and a sample changes nothing.
    settled: bool,
}

/// What a string held until its note is let go holds: longer than any song.
const HELD: u64 = u64::MAX / 4;

impl Guitar {
    /// A guitar for a node: `strings` strings a take (at least one; twice as
    /// many where it is strung in octaves), each held until its note is let
    /// go ([`Guitar::release`]), the hold a note is played with only a hint
    /// for how (a short one palm-muted, a tremolo's strokes); played as into
    /// an amp where the patch has one (a magnetic pickup, a chug stopped by
    /// the hand), with no rig of its own: each take comes out dry
    /// ([`Guitar::run_takes`]), for a rig after it.
    pub fn for_node(rate: f32, patch: Patch, lowest: f32, seed: u32, strings: usize) -> Guitar {
        // (One course is one string: no second take, no octave over it.)
        let strings = if patch.single { 1 } else { strings.max(1) };
        let patch = patch.bounded();
        let takes = if patch.double != 0.0 { 2 } else { 1 };
        let per = if patch.octave > 0.0 {
            strings * 2
        } else {
            strings
        };
        let strings_total = takes * per;
        let slots = (0..strings_total)
            .map(|i| Slot {
                nut: open_hz(lowest, strings, i % strings)
                    * if i % per >= strings { 2.0 } else { 1.0 },
                owner: None,
                released: false,
                base: 0.0,
                ks: {
                    let mut ks = KsString::new(
                    rate,
                    lowest * 2f32.powf(-f32::from(Touch::FAR) / 12.0),
                    110.0,
                    patch.ring,
                    patch.bright,
                    seed,
                );
                    ks.wear(patch.wear);
                    ks
                },
                take: i / per,
                hz: 110.0,
                // No note yet: an unplayed string is at no pitch.
                target: 0.0,
                ring: patch.ring,
                vel: 0.0,
                palm: false,
                habit: false,
                asked: -1.0,
                lies: 0.0,
                pick: Pick::OWN,
                rock: 1.0,
                rocked: false,
                feed: 0.0,
                howl: Biquad::bandpass(rate, HOWLS, 2.0),
                last: 0.0,
                dead: false,
                node: 0,
                way: Way::Down,
                force: 1.0,
                tremolo: false,
                brushed: false,
                nth: None,
                root: 0.0,
                over: i % per >= strings,
                again: None,
                glide: None,
                wait: None,
                hold: 0,
                open: 1.0,
                age: 0,
                t: 0,
                vib: 0.0,
                own: [1.0; 3],
                aging: 0,
                push: 1.0,
                pushed: 1.0,
                level: 1.0,
            })
            .collect();
        let ways = Ways {
            slide: if patch.glide > 0.0 {
                1.0 - (-(RETUNE as f32) / (patch.glide * rate)).exp()
            } else {
                1.0
            },
            stop: (-6.9 / (STOP * rate).max(1.0)).exp(),
            howl_full: HOWL_FULL * if patch.pickup { stroke(0.75, patch.touch) } else { 0.75 },
            tuning: [1.0; 2],
        };
        let mut guitar = Guitar {
            rate,
            patch,
            made: patch,
            lowest,
            slots,
            keys: false,
            tone: [OnePole::new(rate, 400.0 * 2f32.powf(5.0 * patch.bright.clamp(0.0, 1.0))); 2],
            coil: [{
                let bright = patch.bright.clamp(0.0, 1.0);
                Biquad::lowpass(rate, 2200.0 + 2300.0 * bright, 1.2 + 1.6 * bright)
            }; 2],
            magnetic: patch.pickup || patch.voicing.is_some(),
            seed,
            clock: 0,
            chord: 0,
            // (As many as it has strings: every note of a sample is in order.)
            struck: vec![(0.0, false); strings_total],
            next_stroke: 0,
            last_up: None,
            held_pick: Pick::OWN,
            push: 1.0,
            pushed: 1.0,
            ways,
            tuning: 2f32.powf(TUNING * White::new(seed ^ 0x7E57).sample() / 1200.0),
            jitter: White::new(seed ^ 0x6A17),
            stolen: 0,
            settled: false,
        };
        guitar.ways.tuning = [guitar.tuned(0, 1.0), guitar.tuned(1, 1.0)];
        if guitar.magnetic {
            for s in &mut guitar.slots {
                s.ks.listen([patch.place - COILS, patch.place + COILS]);
            }
        }
        guitar
    }

    /// Play an unstrung keyboard part (one independent string per key,
    /// limited only by the song's polyphony budget). Not a fretted neck.
    pub fn as_keys(mut self) -> Self {
        self.keys = true;
        self
    }

    /// How many strings it has (every take's, octave strings too).
    pub fn strings_total(&self) -> usize {
        self.slots.len()
    }

    /// The owner of string `i` while its note holds it (struck and not let
    /// go): the note its `Off` and its own values are for. None for a string
    /// let go, ringing out, or never played.
    pub fn held_by(&self, i: usize) -> Option<u64> {
        self.slots.get(i).filter(|s| s.held()).and_then(|s| s.owner)
    }

    /// String `i` sounds `pitch` semitones from where its note was struck or
    /// bent to, at `gain` (a level): its note's own expression ([`held_by`](
    /// Guitar::held_by) says whose). Its pitch follows within [`RETUNE`]
    /// samples, its level at once.
    pub fn express_string(&mut self, i: usize, pitch: f32, gain: f32) {
        let push = if pitch.is_finite() {
            2f32.powf(pitch.clamp(-24.0, 24.0) / 12.0)
        } else {
            1.0
        };
        let gain = if gain.is_finite() {
            gain.clamp(0.0, 16.0)
        } else {
            1.0
        };
        if let Some(s) = self.slots.get_mut(i) {
            s.push = push;
            s.level = gain;
        }
    }

    /// What the hands do to string `i` while its note holds it, otherwise than
    /// by themselves: how much of the `palm` lies on it (0..1; under 0 by
    /// habit: half of it on a short note, none on a long one), how wide it is
    /// rocked (times its own) and how much of the amp's sound gets back into
    /// it (0..1). ([`held_by`](Guitar::held_by) says whose.)
    pub fn handle_string(&mut self, i: usize, palm: f32, vibrato: f32, feedback: f32) {
        if let Some(s) = self.slots.get_mut(i) {
            s.asked = if palm >= 0.0 { palm.min(1.0) } else { -1.0 };
            s.rock = if vibrato.is_finite() { vibrato.clamp(0.0, 4.0) } else { 1.0 };
            s.feed = crate::unit(feedback);
        }
    }

    /// How the pick is held from the next note on.
    pub fn hold_pick(&mut self, pick: Pick) {
        let held = |x: f32| if x.is_finite() { x.clamp(-1.0, 1.0) } else { 0.0 };
        self.held_pick = Pick {
            place: held(pick.place),
            hardness: held(pick.hardness),
            slide: held(pick.slide / LONGEST_GLIDE) * LONGEST_GLIDE,
        };
    }

    /// The strings driven `gain` times as hard into what follows.
    pub fn drive(&mut self, gain: f32) {
        self.push = if gain.is_finite() { gain.clamp(0.0, 16.0) } else { 1.0 };
    }

    /// Its patch moved from the one it was made with, from the next pick:
    /// `bright` added to its brightness (and its pickup's or body's tone
    /// with it), its ring and its palm's pressure (the frequency a muted
    /// note keeps) times `ring` and `mute`.
    pub fn voice(&mut self, bright: f32, ring: f32, mute: f32) {
        let m = self.made;
        let finite = |x: f32, or: f32| if x.is_finite() { x } else { or };
        let bright = (m.bright + finite(bright, 0.0)).clamp(0.0, 1.0);
        self.patch.bright = bright;
        self.patch.ring = m.ring * finite(ring, 1.0).clamp(0.1, 4.0);
        self.patch.mute = m.mute * finite(mute, 1.0).clamp(0.25, 4.0);
        for t in &mut self.tone {
            t.set(&[400.0 * 2f32.powf(5.0 * bright)]);
        }
        for c in &mut self.coil {
            c.set(&[2200.0 + 2300.0 * bright, 1.2 + 1.6 * bright, 0.0]);
        }
    }

    /// How many strings were taken from another note while it sounded,
    /// since last asked (a pool too small for what is played).
    pub fn steals(&mut self) -> u32 {
        std::mem::take(&mut self.stolen)
    }

    /// Whether nothing sounds and nothing will until it is played again:
    /// once true, a sample is exact silence and changes nothing, so not
    /// running it is the same as running it.
    pub fn quiet(&self) -> bool {
        self.settled
    }

    /// Lets every string go and clears every bit of state in place: a
    /// fresh guitar (its tuning and its player's hand as they were made).
    /// Put back as `made` is (a copy of this guitar as it was made, kept
    /// for this): every string silent and as made, every filter at rest,
    /// the clock and the timing noise from the start. Allocates nothing.
    pub fn restore(&mut self, made: &Guitar) {
        let Guitar {
            rate,
            patch,
            made: first,
            lowest,
            slots,
            keys,
            tone,
            coil,
            magnetic,
            seed,
            clock,
            chord,
            struck,
            next_stroke,
            last_up,
            held_pick,
            push,
            pushed,
            tuning,
            ways,
            jitter,
            stolen,
            settled,
        } = made;
        for (s, m) in self.slots.iter_mut().zip(slots) {
            s.restore(m);
        }
        self.seed = *seed;
        self.keys = *keys;
        (self.rate, self.patch, self.made, self.lowest) = (*rate, *patch, *first, *lowest);
        (self.tone, self.coil, self.magnetic) = (*tone, *coil, *magnetic);
        (self.clock, self.chord) = (*clock, *chord);
        for (s, m) in self.struck.iter_mut().zip(struck) {
            *s = *m;
        }
        (self.next_stroke, self.last_up) = (*next_stroke, *last_up);
        (self.held_pick, self.push, self.pushed) = (*held_pick, *push, *pushed);
        (self.tuning, self.ways, self.jitter) = (*tuning, *ways, *jitter);
        (self.stolen, self.settled) = (*stolen, *settled);
    }

    pub fn patch(&self) -> &Patch {
        &self.patch
    }

    fn takes(&self) -> usize {
        if self.patch.double != 0.0 { 2 } else { 1 }
    }

    /// Find the fretting hand's position on the last course played. Keep
    /// the other notes ringing if possible, then prefer a short shift and
    /// a low fret. The comparison is in the instrument's tuning, not the
    /// few cents this player or this take happens to be out.
    fn finger(&self, take: usize, over: bool, hz: f32) -> Option<usize> {
        let candidates = self.slots.iter().enumerate()
            .filter(|(_, s)| s.take == take && s.over == over);
        let detune = self.tuned(take, 1.0);
        let fret = |s: &Slot, note: f32| 12.0 * (note / (s.nut * detune)).log2();
        let position = candidates.clone().filter(|(_, s)| s.age != 0)
            .max_by_key(|(_, s)| s.age)
            .map_or(0.0, |(_, s)| fret(s, s.base).clamp(0.0, 24.0));
        candidates.min_by_key(|(_, s)| {
            let other = (s.target - hz).abs() > 0.01 * hz;
            let at = fret(s, hz);
            let shift = (at - position).abs() + 0.35 * at;
            let cost = if self.keys { 0 } else { (100.0 * shift) as u32 };
            (
                !self.keys && at < -0.001,
                other,
                s.held(),
                !self.keys && at > 24.001,
                if s.held() { s.age } else { 0 },
                cost,
                s.age,
            )
        }).map(|(i, _)| i)
    }

    /// A later note of this strum may need the only course that the hand
    /// chose for an earlier one. Follow an augmenting path through the
    /// *pending* fingers, never through a note already sounding. Move the
    /// appointments, not the physical strings or their waves. The visited
    /// set bounds recursion to the neck (two takes, octave courses too).
    fn make_room(
        &mut self,
        take: usize,
        over: bool,
        hz: f32,
        seen: &mut [bool; 4 * STRINGS],
    ) -> Option<usize> {
        let detune = self.tuned(take, 1.0);
        for i in (0..self.slots.len()).rev() {
            let s = self.slots.get(i)?;
            let open = detune * s.nut;
            if s.take != take || s.over != over || hz < 0.99999 * open || hz > 4.0001 * open {
                continue;
            }
            if std::mem::replace(seen.get_mut(i)?, true) {
                continue;
            }
            if !s.held() {
                return Some(i);
            }
            if s.nth.is_some()
                && let Some(j) = self.make_room(take, over, s.base, seen)
                && let Ok([a, b]) = self.slots.get_disjoint_mut([i, j])
            {
                std::mem::swap(a, b);
                std::mem::swap(&mut a.ks, &mut b.ks);
                std::mem::swap(&mut a.nut, &mut b.nut);
                return Some(i);
            }
        }
        None
    }

    fn strike(
        &mut self,
        take: usize,
        (hz, vel): (f32, f32),
        hold: u64,
        (wait, nth, root): (u32, Option<usize>, f32),
        (touch, way, own): (Touch, Way, bool),
        owner: Option<u64>,
    ) {
        self.clock += 1;
        // (The string an octave over its note's own.)
        let over = hz > 1.5 * root;
        // A harmonic rings like an open note however short it is written
        // (a palm on the string would take it out), on the string under it.
        let node = self.node(hz, touch);
        let hz = hz / node.max(1) as f32;
        let Some(mut i) = self.finger(take, over, hz) else {
            return;
        };
        if !self.keys && self.chord > 1
            && self.slots.get(i).is_some_and(|s| {
                (s.target - hz).abs() > 0.01 * hz
                    && (s.held() || hz > 4.0001 * self.tuned(take, s.nut))
            })
            && let Some(free) = self.make_room(take, over, hz, &mut [false; 4 * STRINGS])
        {
            i = free;
        }
        // (A string still sounding another pitch, taken: a steal. One at
        // this pitch is picked again, as a hand does.)
        if let Some(s) = self.slots.get(i)
            && s.held()
            && (s.target - hz).abs() > 0.01 * hz
            && s.owner != owner
        {
            self.stolen = self.stolen.saturating_add(1);
        }
        self.settled = false;
        let p = self.patch;
        let dead = touch == Touch::Dead;
        let short = (hold as f32) < p.palm * self.rate;
        let palm =
            !dead && node == 0 && touch != Touch::Tremolo && (touch == Touch::Muted || short);
        // (Between two players' slowest and fastest; none drawn for a patch
        // without a hand, which plays as it always has.)
        let own_vibrato = if p.hand > 0.0 {
            [0.14, 0.35, 0.45].map(|by| 1.0 + by * p.hand * self.jitter.sample())
        } else {
            [1.0; 3]
        };
        let held_pick = self.held_pick;
        let brushed = p.pickup && p.contact > 0.0 && touch == Touch::Tremolo;
        let wait = if brushed {
            wait.max((p.contact * self.rate) as u32)
        } else {
            wait
        };
        let clock = self.clock;
        // Keyboard notes get the timbre of first position on an independent
        // neck, regardless of how many keys happen to be held.
        let detune = self.tuned(take, 1.0);
        if let Some(s) = self.slots.get_mut(i) {
            if self.keys || p.single {
                // A monophonic lead is one *voice*, not a 54-fret bass
                // string. The keyboard extends up to the high E course.
                let low = if over { 2.0 * self.lowest } else { self.lowest };
                let high = crate::hz(64.0);
                s.nut = if hz >= high * detune {
                    high
                } else {
                    (0..STRINGS).rev().map(|i| open_hz(low, STRINGS, i))
                        .find(|open| open * detune <= hz * 1.00001).unwrap_or(low)
                };
            }
            // Assign an independent scrape stream on first use, not by
            // slot number (which depends on the song's voice budget).
            // Like the wave, its state carries over between strokes.
            if s.age == 0 {
                let first = (clock as u32).wrapping_sub(1);
                s.ks.pick_noise(self.seed.wrapping_add(first.wrapping_mul(7919)));
            }
            (s.owner, s.base, s.released) = (owner, hz, false);
            s.hz = hz;
            s.target = hz;
            s.ring = match (palm, p.pickup) {
                _ if dead => DEAD_RING,
                (true, true) => PALM_RING,
                (true, false) => 0.22,
                (false, _) => p.ring,
            };
            s.vel = vel;
            (s.palm, s.habit, s.asked, s.lies) = (palm, palm, -1.0, 0.0);
            (s.rock, s.rocked) = (1.0, false);
            // (Struck, it is slid as the patch has it: a scoop.)
            s.pick = Pick { slide: -1.0, ..held_pick };
            (s.feed, s.last) = (0.0, 0.0);
            s.howl.reset();
            s.dead = dead;
            s.node = node;
            s.way = way;
            s.force = 1.0;
            s.tremolo = own;
            s.brushed = brushed;
            s.nth = nth;
            s.root = root;
            s.again = None;
            s.glide = None;
            s.wait = Some(wait);
            s.hold = HELD;
            s.age = clock;
            (s.t, s.vib, s.aging) = (0, 0.0, 0);
            s.own = own_vibrato;
            (s.push, s.pushed, s.level) = (1.0, 1.0, 1.0);
        }
    }

    /// The node a harmonic sounding `hz` is touched at: a quarter of the
    /// string two octaves under it, the middle of the one an octave under
    /// where the guitar has no string that low, and none (0) for a note
    /// that is not a harmonic or too low to be one.
    fn node(&self, hz: f32, touch: Touch) -> u32 {
        let fits = |node: f32| hz / node >= self.lowest;
        match touch {
            Touch::Harmonic if fits(4.0) => 4,
            Touch::Harmonic if fits(2.0) => 2,
            _ => 0,
        }
    }

    /// A node's note, `owner` its occurrence: at `hz`, `vel` 0..1, held until
    /// [`Guitar::release`] (`hold` is how it is played: a short one
    /// palm-muted, a tremolo's strokes, a bend's time), with `touch`. Which
    /// string it takes is the hand's choice among courses that can reach
    /// the pitch. A repeated note re-picks its course; taking a different
    /// held pitch counts a steal. Pitch decides which string a
    /// note takes, never which note a command reaches. With `legato`, on a
    /// patch that glides, the latest held string is the new note's and
    /// slides there (its old note no longer has it); without a glide, an
    /// electric hammers on or pulls off. A bend or a slide is a new pick,
    /// then that string moved: the note is its own from the start.
    pub fn start(
        &mut self,
        owner: u64,
        touch: Touch,
        (hz, vel): (f32, f32),
        hold: u64,
        legato: bool,
        elapsed: u64,
    ) {
        let fresh = match touch {
            Touch::Bend(by) | Touch::Slide(by) => {
                self.pick(hz, vel, hold, false, Touch::Picked, Some(owner));
                self.bend_owned(owner, by, hold, matches!(touch, Touch::Slide(_)));
                false
            }
            // (Legato where there is a string to slide; where there is none,
            // a pick of its own.)
            Touch::Picked => !self.pick(hz, vel, hold, legato, touch, Some(owner)),
            _ => {
                self.pick(hz, vel, hold, false, touch, Some(owner));
                false
            }
        };
        if fresh {
            self.scoop_owned(owner, vel);
        }
        if elapsed > 0 {
            self.enter_late(owner, elapsed);
        }
    }

    /// The strings `owner` holds, entered `elapsed` samples into their note
    /// (a seek into it): struck as they were (the same velocity, so the
    /// same pick and the same drive into an amp), now, with the energy the
    /// string's ring has left them by then, their onset rung through unheard
    /// ([`LATE_AGING`] of it), and at the pitch their gesture has reached (a
    /// scoop or a bend that far along, a vibrato that far in).
    fn enter_late(&mut self, owner: u64, elapsed: u64) {
        let rate = self.rate;
        let (glide, vibrato) = (self.patch.glide, self.patch.vibrato.0);
        let by = u32::try_from(elapsed).unwrap_or(u32::MAX);
        let aging = by.min((LATE_AGING * rate) as u32);
        let its = |s: &&mut Slot| s.owner == Some(owner) && s.held();
        for s in self.slots.iter_mut().filter(its) {
            // (Rung down by the rest: the string rings `aging` of it itself.)
            let rung = (by - aging) as f32 / rate / s.ring.max(1e-3);
            s.force *= 10f32.powf(-3.0 * rung);
            (s.wait, s.nth, s.aging) = (Some(0), None, aging);
            s.t = by;
            s.vib = (vibrato * s.own[0] * by as f32 / rate).fract();
            match s.glide.as_mut() {
                Some(g) => {
                    g.left = g.left.saturating_sub(by);
                    if g.left == 0 {
                        s.hz = s.target;
                        s.glide = None;
                    } else {
                        s.hz = g.at(s.target);
                    }
                }
                // (A scoop rising into its note, as far as it has.)
                None if glide > 0.0 => {
                    let left = (-(by as f32) / (glide * rate)).exp();
                    s.hz = s.target + (s.hz - s.target) * left;
                }
                None => s.hz = s.target,
            }
        }
    }

    /// A lead's hard stroke ([`Patch::scoop`]): the strings `owner` holds
    /// start a semitone or two under their note, and rise into it.
    fn scoop_owned(&mut self, owner: u64, vel: f32) {
        let under: f32 = match vel {
            _ if !self.patch.scoop || self.patch.glide <= 0.0 => return,
            v if v > 0.75 => 2.0,
            v if v > 0.55 => 1.0,
            _ => return,
        };
        let low = 2f32.powf(-under / 12.0);
        let its = |s: &&mut Slot| s.owner == Some(owner) && s.held();
        for s in self.slots.iter_mut().filter(its) {
            s.hz = s.target * low;
        }
    }

    /// The strings `owner` holds start for `by` semitones from where they
    /// were struck, to be there in `over` samples.
    fn bend_owned(&mut self, owner: u64, by: i8, over: u64, frets: bool) {
        let by = by.clamp(-Touch::FAR, Touch::FAR);
        let ratio = 2f32.powf(f32::from(by) / 12.0);
        let over = u32::try_from(over).unwrap_or(u32::MAX).max(1);
        let its = |s: &&mut Slot| s.owner == Some(owner) && s.held();
        for s in self.slots.iter_mut().filter(its) {
            s.glide = Some(Glide {
                from: s.hz,
                over,
                left: over,
                frets,
            });
            s.target *= ratio;
        }
    }

    /// The fretting hand lets go of the strings `owner` holds, and of no
    /// other's. Whether it held any.
    pub fn release(&mut self, owner: u64) -> bool {
        let its = |s: &&mut Slot| s.owner == Some(owner) && s.held();
        let mut any = false;
        for s in self.slots.iter_mut().filter(its) {
            // (Its note's no more: no command reaches it, no note slides it,
            // taking it is no steal. The hand damps it on the next sample.)
            (s.hold, s.wait, s.again) = (1, None, None);
            (s.owner, s.released) = (None, true);
            any = true;
        }
        any
    }

    /// This guitar's string for a note asked at `hz`, as `take` tunes it.
    fn tuned(&self, take: usize, hz: f32) -> f32 {
        let p = self.patch;
        let hz = if p.pickup { hz * self.tuning } else { hz };
        if take == 0 {
            hz
        } else {
            hz * 2f32.powf(p.double / 1200.0)
        }
    }

    /// Change fret without a stroke. All courses of the latest held note
    /// move together. A destination below the nut needs a new string.
    fn connect(&mut self, hz: f32, vel: f32, owner: Option<u64>) -> bool {
        let Some(last) = self.slots.iter().filter(|s| s.held())
            .max_by_key(|s| s.age).and_then(|s| s.owner) else {
            return false;
        };
        let its = |s: &Slot| s.held() && s.owner == Some(last);
        let above = |s: &Slot| if s.root > 0.0 { s.base / s.root } else { 1.0 };
        if !self.keys && !self.patch.single && self.slots.iter().any(|s| its(s) && hz * above(s) < 0.99999 * s.nut) {
            return false;
        }
        let patch = self.patch;
        let slide = self.held_pick.slide;
        let hammered = if slide < 0.0 { patch.glide == 0.0 } else { slide == 0.0 };
        let tuning = [self.tuned(0, 1.0), self.tuned(1, 1.0)];
        for s in self.slots.iter_mut().filter(|s| its(s)) {
            let detune = tuning.get(s.take).copied().unwrap_or(1.0);
            let root = hz * detune;
            let to = root * above(s);
            s.glide = None;
            (s.target, s.base, s.root) = (to, to, root);
            (s.hold, s.owner) = (HELD, owner);
            (s.level, s.push) = (1.0, 1.0);
            s.pick.slide = slide;
            if hammered && s.wait.is_none() {
                // A hammer strikes the fret sharply; a pull hooks and
                // releases the string in the other direction, more slowly.
                // Estimated contact times and transverse speed fractions.
                let (speed, time) = if to > s.hz { (0.3, 0.001) } else { (-0.4, 0.002) };
                (s.hz, s.pushed, s.ring) = (to, 1.0, patch.ring);
                (s.palm, s.dead, s.node) = (false, false, 0);
                (s.tremolo, s.again) = (false, None);
                s.ks.palm_on(None);
                s.ks.stiffen(stiffness(patch.stiff, s.nut, to / detune));
                s.ks.tune(to, s.ring);
                s.ks.fingertip(speed * stroke(vel, patch.touch), time);
            }
        }
        true
    }

    fn pick(
        &mut self,
        hz: f32,
        vel: f32,
        hold: u64,
        legato: bool,
        touch: Touch,
        owner: Option<u64>,
    ) -> bool {
        let p = self.patch;
        if legato && (p.glide > 0.0 || p.pickup || self.held_pick.slide >= 0.0) && self.connect(hz, vel, owner) {
            return true;
        }
        if p.choke && (self.chord == 0 || p.single) {
            for s in self.slots.iter_mut().filter(|s| s.held()) {
                s.hold = 1;
                s.wait = None;
                s.again = None;
                (s.owner, s.released) = (None, true);
            }
        }
        // Which of this sample's notes it is: a strum strikes them in
        // the strings' order, known when the sample is played
        // ([`Guitar::strum`]). (Past what a strum orders, as they come.)
        let nth = self.chord as usize;
        // A stroke of a tremolo goes the other way to the last (a
        // chord's strings by one stroke); any other stroke ends it.
        let tremolo = touch == Touch::Tremolo;
        if self.chord == 0 {
            self.last_up = tremolo.then(|| self.last_up.is_some_and(|up| !up));
        }
        let way = match self.last_up {
            Some(true) => Way::Up,
            Some(false) => Way::Down,
            None => Way::of(touch),
        };
        let up = way == Way::Up;
        let ordered = self.struck.get_mut(nth).map(|at| *at = (hz, up));
        let strum = match ordered {
            Some(()) => 0,
            None => (nth as f32 * p.strum * self.rate) as u32,
        };
        let nth = ordered.map(|()| nth);
        self.chord += 1;
        // A tremolo's stroke: how long the hand takes at its own speed
        // and what a stroke of this note lasts, the shorter; whether the
        // note is left to the hand (longer than two of its strokes); and
        // how far after its place and how hard this stroke lands.
        let own = self.rate / TREMOLO;
        let (hold, vel, uneven, alone) = if tremolo {
            let between = own.min(hold as f32);
            let after = UNEVEN * between * (0.5 + 0.5 * self.jitter.sample());
            let force = 1.0 + UNEVEN * self.jitter.sample();
            // (Held until the next stroke can have landed.)
            let held = hold + (UNEVEN * between) as u64 + 1;
            (held, vel * force, after as u32, hold as f32 >= 2.0 * own)
        } else {
            (hold, vel, 0, false)
        };
        if alone {
            self.next_stroke = self.stroke_after();
        }
        let late = (p.late * self.rate * (1.0 + 0.3 * self.jitter.sample())) as u32;
        // An electric's player: this guitar's own tuning, and a stroke a
        // few ms off the grid, never the same few. That is what keeps two
        // guitars playing one riff two guitars (the same pick on the
        // same sample is one guitar, twice as loud, in the middle).
        let (hz, strum) = if p.pickup {
            let off = HUMAN * self.rate * (0.5 + 0.5 * self.jitter.sample());
            (hz * self.tuning, strum.saturating_add(off as u32))
        } else {
            (hz, strum)
        };
        for take in 0..self.takes() {
            let (hz, wait) = if take == 0 {
                (hz, strum)
            } else {
                (
                    hz * 2f32.powf(p.double / 1200.0),
                    strum.saturating_add(late),
                )
            };
            let (wait, how) = (wait.saturating_add(uneven), (touch, way, alone));
            self.strike(take, (hz, vel), hold, (wait, nth, hz), how, owner);
            if p.octave > 0.0 {
                let vel = vel * p.octave;
                self.strike(take, (hz * 2.0, vel), hold, (wait, nth, hz), how, owner);
            }
        }
        false
    }

    /// Samples until the hand's next stroke of a tremolo: never quite
    /// the same.
    fn stroke_after(&mut self) -> u32 {
        let between = self.rate / TREMOLO * (1.0 + UNEVEN * self.jitter.sample());
        (between as u32).max(1)
    }

    /// The notes struck in this sample are a chord, strummed: each
    /// string waits its turn, the lowest first on the way down and the
    /// highest first on the way up, `strum` apart.
    fn strum(&mut self) {
        let n = (self.chord as usize).min(self.struck.len());
        let step = self.patch.strum * self.rate;
        let Guitar { struck, slots, .. } = self;
        let notes = struck.get(..n).unwrap_or_default();
        for s in slots.iter_mut() {
            let Some(i) = s.nth.take() else { continue };
            let Some((hz, up)) = notes.get(i).copied() else {
                continue;
            };
            let before = |(j, other): (usize, &(f32, bool))| other.0 < hz || other.0 == hz && j < i;
            let lower = notes.iter().enumerate().filter(|at| before(*at)).count();
            let turn = if up { n - 1 - lower } else { lower };
            s.wait = s
                .wait
                .map(|wait| wait.saturating_add((turn as f32 * step) as u32));
        }
    }

    /// The hand's next stroke of a tremolo: every string held and
    /// tremolo picked is struck again, down and up in turn, a chord's
    /// strings in a strum's order. With none left, the hand stops.
    fn shake(&mut self) {
        let up = self.last_up.is_some_and(|up| !up);
        let p = self.patch;
        let late = (p.late * self.rate * (1.0 + 0.3 * self.jitter.sample())) as u32;
        let force = 1.0 + UNEVEN * self.jitter.sample();
        let step = p.strum * self.rate;
        let picked = |s: &Slot| s.tremolo && s.hold > 1 && s.wait.is_none();
        let mut any = false;
        for i in 0..self.slots.len() {
            let Some(s) = self.slots.get(i).filter(|s| picked(s)) else {
                continue;
            };
            let (take, hz) = (s.take, s.root);
            // Its turn: the strings of its take the stroke meets first,
            // in a strum's order (a string and the one an octave over
            // it, on a guitar strung so, are one turn).
            let first = |o: &&Slot| {
                let sooner = if up { o.root > hz } else { o.root < hz };
                picked(o) && o.take == take && !o.over && sooner
            };
            let turn = self.slots.iter().filter(first).count();
            if let Some(s) = self.slots.get_mut(i) {
                s.way = if up { Way::Up } else { Way::Down };
                s.force = force;
                // (It rings and is held until the stroke gets to it.)
                s.again = Some(
                    ((turn as f32 * step) as u32)
                        .saturating_add(late.saturating_mul(take as u32))
                        .max((p.contact * self.rate) as u32),
                );
                any = true;
            }
        }
        self.last_up = Some(up);
        self.next_stroke = if any { self.stroke_after() } else { 0 };
    }

    /// Every string stops at once: the hand lifting, a stop in a riff.
    pub fn choke(&mut self) {
        for s in &mut self.slots {
            s.hold = s.hold.min(1);
            s.wait = None;
            s.again = None;
            (s.owner, s.released) = (None, true);
        }
    }

    /// How loud the strings ring now.
    pub fn level(&self) -> f32 {
        self.slots.iter().map(|s| s.ks.level()).sum()
    }

    /// The next sample of each take, dry, at the patch's gain (a guitar
    /// with one take gives it twice), for a rig after it: a node's guitar
    /// ([`Guitar::for_node`]). Once every string has rung out and the pickup's
    /// filters with them, they are let go to exact zero and it is quiet
    /// ([`Guitar::quiet`]): from there a sample is silence and changes
    /// nothing, until it is played.
    pub fn run_takes(&mut self) -> [f32; 2] {
        if self.settled {
            return [0.0; 2];
        }
        let (a, b) = self.strings();
        if self.pushed != self.push {
            // (Turned within some milliseconds, never at once.)
            self.pushed += (self.push - self.pushed) / (0.004 * self.rate).max(1.0);
            if (self.pushed - self.push).abs() < 1e-4 * self.push {
                self.pushed = self.push;
            }
        }
        let g = self.patch.gain * self.pushed;
        let b = if self.takes() == 2 { b } else { a };
        // (Its sound first: while there is any, nobody asks the strings.)
        let rung_out = a.abs() < 1e-7
            && b.abs() < 1e-7
            && self.next_stroke == 0
            && self.chord == 0
            && self.slots.iter().all(Slot::idle);
        if rung_out {
            self.tone.iter_mut().for_each(OnePole::reset);
            self.coil.iter_mut().for_each(Biquad::reset);
            self.settled = true;
            return [0.0; 2];
        }
        [a * g, b * g]
    }

    /// The strings' next sample, each take's through its pickup.
    fn strings(&mut self) -> (f32, f32) {
        if self.chord > 0 {
            self.strum();
            self.chord = 0;
        }
        if self.next_stroke > 0 {
            self.next_stroke -= 1;
            if self.next_stroke == 0 {
                self.shake();
            }
        }
        let p = &self.patch;
        let Ways {
            slide,
            stop,
            howl_full,
            tuning,
        } = self.ways;
        let mut sum = [0.0f32; 2];
        let sharp_samples = (0.12 * self.rate) as u32;
        let mute_hz = if p.mute > 0.0 { p.mute } else { 650.0 };
        let contact = p.contact * self.rate;
        let muted = if p.pickup { PALM_RING } else { 0.22 };
        let mut jitter = self.jitter;
        // A bright string is picked hard, a dull one round; no two strokes
        // of a pick land in the same place.
        let pickup = p.pickup;
        let hand = pickup && p.voicing.is_some();
        // What strikes the string: a pick on its way down or up, or a
        // fingertip. As hard as the string's own brightness `bright`
        // says and as the stroke is (a soft one lets the string go
        // round, a hard one with the pick's edge, scraping), at its place
        // on the string, the way it is going.
        let mut pick = |s: &mut Slot, vel: f32, bright: f32| {
            let hardness = (0.3 + 0.65 * bright) * (0.15 + 0.85 * vel.clamp(0.0, 1.0));
            let place = if pickup { PLECTRUM_AT } else { PICK_AT };
            let (force, at, hardness) = match s.way {
                Way::Down => (s.force, place, hardness),
                Way::Up => (-UP_FORCE * s.force, place, hardness + UP_TIP),
                // (As far aside as a pick: the wave is as much lower
                // as it is wider.)
                Way::Finger => {
                    // (A pickup hears a rounded wave weaker for its width:
                    // less is taken off.)
                    let wider = if pickup { 0.6 } else { PICK_AT / FINGER_AT };
                    let force = s.force * wider;
                    (force, FINGER_AT, hardness * FINGER_SOFT)
                }
            };
            let Pick { place, hardness: by, .. } = s.pick;
            let (at, hardness, slip) = if place == 0.0 && by == 0.0 {
                (at, hardness, p.slip)
            } else {
                let at = (at * 4f32.powf(place)).clamp(0.025, 0.48);
                (at, (hardness + 0.3 * by).clamp(0.02, 1.0), p.slip * 2f32.powf(-1.5 * by))
            };
            let (at, hardness) = (
                at + PICK_MOVES * jitter.sample(),
                hardness * (1.0 + 0.08 * jitter.sample()),
            );
            if pickup {
                // (How hard the string is driven into the coil and the amp
                // after it: as a player's hand eases off, and the amp with
                // it, as a volume knob rolled back does.)
                let amp = stroke(vel, p.touch) * force;
                let slip = slip * if s.brushed { SLANT } else { 1.0 };
                s.ks.plectrum(amp, at, hardness, slip, s.brushed);
            } else {
                // (Off a body the burst has no way round: an upstroke is
                // the softer one. A higher note gives up more of itself to
                // the string's loop and the tone after it: it is picked as
                // much harder as keeps the register level.)
                let level = register(s.base);
                s.ks.pick(vel * level * force.abs(), at, hardness);
            }
        };
        for s in &mut self.slots {
            if s.idle() {
                continue;
            }
            match s.wait {
                Some(0) => {
                    s.wait = None;
                    s.open = 1.0;
                    // (At the pitch its note's expression puts it, from the
                    // first sample.)
                    s.pushed = s.push;
                    s.lies = s.palm_to_be();
                    let mut own = s.habit.then_some(mute_hz);
                    if s.asked >= 0.0 && !s.dead && s.node == 0 {
                        s.palm = s.lies > 0.25;
                        (own, s.ring) = Slot::laid(s.lies, mute_hz, p.ring, muted);
                    }
                    let start_hz = s.push
                        * if s.palm {
                            s.hz * (1.0 + PALM_SHARP)
                        } else {
                            s.hz
                        };
                    // (A harmonic's finger is laid on the loop as it is
                    // a period long: its string is left slack.)
                    let detune = tuning.get(s.take).copied().unwrap_or(1.0);
                    let b = stiffness(p.stiff, s.nut, s.base / detune);
                    s.ks.stiffen(if s.node > 0 { 0.0 } else { b });
                    if pickup {
                        // A palm mute is picked as hard as an open note:
                        // the hand on the strings is what darkens and
                        // shortens it.
                        s.ks.palm(own);
                        s.ks.tune(start_hz, s.ring);
                        pick(s, s.vel, p.bright);
                    } else {
                        // Off a body, a palm mute damps the string at the
                        // bridge so highs die fast and the attack is
                        // softer and warmer than an open note.
                        let bright = if s.palm { 0.6 * p.bright } else { p.bright };
                        let vel = s.vel * if s.palm { 0.75 } else { 1.0 };
                        s.ks.palm(own);
                        s.ks.set_bright(bright);
                        s.ks.tune(start_hz, s.ring);
                        pick(s, vel, bright);
                    }
                    if s.node > 0 {
                        s.ks.touch(s.node);
                    }
                    // (Entered late: the onset rung through unheard.)
                    for _ in 0..std::mem::take(&mut s.aging) {
                        s.ks.run(0.0);
                    }
                }
                Some(n) => s.wait = Some(n - 1),
                None => {}
            }
            // The hand's next stroke of a tremolo reaches a string still
            // held: struck again as it is fretted.
            match s.again {
                Some(0) if s.hold > 1 && s.wait.is_none() => {
                    s.again = None;
                    pick(s, s.vel, p.bright);
                    if s.node > 0 {
                        s.ks.touch(s.node);
                    }
                }
                Some(n) if n > 0 && s.hold > 1 => s.again = Some(n - 1),
                _ => s.again = None,
            }
            if s.wait.is_none() && s.hold == 1 {
                // The hands stop the string: it is damped (and stays
                // damped: no retune after this restores the ring).
                s.hold = 0;
                s.ring = STOP_RING;
                s.ks.damp(s.ring);
            } else if s.wait.is_none() && s.hold > 0 {
                s.hold -= 1;
                s.t = s.t.saturating_add(1);
                // A bend is there on the sample its time is over,
                // wherever that falls between two retunings.
                let lands = s.glide.as_mut().is_some_and(|g| {
                    g.left = g.left.saturating_sub(1);
                    g.left == 0
                });
                let turns = s.t.is_multiple_of(RETUNE);
                // (What the hands do is worked out when the string is retuned.)
                if turns || lands || s.t == sharp_samples {
                    let to_be = s.palm_to_be();
                    let moves = s.lies != to_be;
                    if moves && turns {
                        let by = RETUNE as f32 / (PALM_MOVES * self.rate);
                        s.lies += (to_be - s.lies).clamp(-by, by);
                        let (hz, ring) = Slot::laid(s.lies, mute_hz, p.ring, muted);
                        s.ring = ring;
                        s.palm = s.lies > 0.25;
                        s.ks.palm_on(hz);
                    }
                    // (One that is not rocked by itself is, from more than its own.)
                    let (rocks, wide_as) = if p.vibrato.1 > 0.0 {
                        (p.vibrato.0, p.vibrato.1 * s.rock)
                    } else {
                        (ROCKS.0, ROCKS.1 * (s.rock - 1.0).max(0.0))
                    };
                    let settling = s.palm && s.t <= sharp_samples;
                    if p.vibrato.1 > 0.0
                        || wide_as > 0.0
                        || s.rocked
                        || moves
                        || s.target != s.hz
                        || settling
                        || s.push != s.pushed
                    {
                        match s.glide {
                            // A bend: so much of the way (in pitch) as of
                            // its time is gone; a slide, the frets passed.
                            Some(g) if !lands => s.hz = g.at(s.target),
                            Some(_) => s.hz = s.target,
                            // (Asked for in seconds, it is there but for a
                            // twentieth of the way when they are over.)
                            None if s.pick.slide > 0.0 => {
                                let over = s.pick.slide * self.rate / 3.0;
                                s.hz += (s.target - s.hz) * (1.0 - (-(RETUNE as f32) / over).exp());
                            }
                            None => s.hz += (s.target - s.hz) * slide,
                        }
                        let [fast, wide, soon] = s.own;
                        s.vib = (s.vib + rocks * fast * RETUNE as f32 / self.rate).fract();
                        let (after, rise) = p.vibrato_in;
                        // (A hand that rocks it wider begins the sooner.)
                        let after = after * soon / s.rock.max(1.0);
                        let ramp = ((s.t as f32 / self.rate - after) / rise.max(1e-3)).clamp(0.0, 1.0);
                        let round = std::f32::consts::TAU * s.vib;
                        // (A finger's: from the note up and back to it.)
                        let up = 0.5 - 0.5 * round.cos();
                        let hand = if p.vibrato.1 > 0.0 { p.hand } else { 1.0 };
                        let sway = round.sin() + hand * (up - round.sin());
                        let wobble = wide_as * wide * ramp * sway;
                        s.rocked = wobble != 0.0;
                        let sharp = if s.palm && s.t < sharp_samples {
                            1.0 + PALM_SHARP * (-(s.t as f32) / (PALM_SHARP_T * self.rate)).exp()
                        } else {
                            1.0
                        };
                        s.pushed = s.push;
                        s.ks.tune(s.hz * sharp * s.push * 2f32.powf(wobble / 12.0), s.ring);
                    }
                }
                if lands {
                    s.glide = None;
                }
            }
            // A string let go and rung out is skipped: no cost, and no
            // denormals ringing on in its loop.
            if s.wait.is_none() && s.hold == 0 && s.ks.level() < 1e-6 {
                continue;
            }
            // A hand stops a chug, or the last stroke of a riff that
            // chokes: only there, and only into an amp, is the string's
            // sound taken out at once. A note let go rings down as a
            // string does.
            if hand && (s.palm || s.dead || p.choke) && s.wait.is_none() && s.hold == 0 {
                s.open = if s.open > 1e-6 { s.open * stop } else { 0.0 };
            }
            // What the amp puts back into a held string, open under the palm:
            // the partial that answers grows until the amp is full.
            let fed = if s.feed > 0.0 && s.hold > 0 && s.wait.is_none() {
                let at = s.hz * s.push;
                if s.t.is_multiple_of(RETUNE) {
                    s.howl.set(&[Slot::howls_at(at), 2.0, 0.0]);
                }
                let grows = s.feed * (1.0 - s.lies) * HOWL_GROWS / at.max(20.0);
                grows * howl_full * crate::shape::soft(s.howl.run(s.last) / howl_full)
            } else {
                0.0
            };
            let y = s.ks.run(fed);
            s.last = y;
            if s.brushed
                && let Some(left) = s.wait.or(s.again).map(|n| n as f32)
                && left < contact
            {
                s.ks.brush(PLECTRUM_AT, GRIP * (1.0 - left / contact));
            }
            let y = if self.magnetic {
                s.ks.heard()
            } else {
                y
            };
            if let Some(x) = sum.get_mut(s.take) {
                *x += y * s.open * s.level;
            }
        }
        self.jitter = jitter;
        let [a, b] = sum;
        let (a, b) = if self.magnetic {
            // The coil, and its core near saturation on a loud stroke.
            let [ca, cb] = &mut self.coil;
            let core = |x: f32| x / (1.0 + 0.05 * x * x).sqrt();
            (core(ca.run(a)), core(cb.run(b)))
        } else {
            let [ta, tb] = &mut self.tone;
            (ta.run(a), tb.run(b))
        };
        (a, b)
    }
}
